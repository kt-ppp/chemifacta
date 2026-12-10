//! Display-independent, transactional LAB simulation. See docs/lab/M3b.md.
#![doc = include_str!("../../../docs/lab/M3b.md")]
pub mod air_separation;
pub mod aluminium;
pub mod ammonia_recovery;
pub mod bayer;
pub mod blank;
mod brine_adapter;
pub mod brine_purification;
pub mod cellulose;
mod chemistry;
pub mod chlor_alkali;
pub mod coal_gas;
pub mod coke_oven;
pub mod copper;
pub mod copper_fire;
pub mod copper_panel;
pub mod copper_refining;
pub mod copper_wet;
pub mod cuprous;
pub mod dry_plate;
pub mod dyeing;
pub mod electro;
pub mod fermentation;
pub mod fertilizer;
pub mod food;
pub mod glass;
pub mod high_pressure;
pub mod lead;
pub mod lead_acid;
pub mod leclanche;
pub mod lime;
pub mod nickel;
pub mod pharma;
pub mod photo;
pub mod porcelain;
pub mod potmaterials;
pub mod silicon;
pub mod silver;
pub use brine_adapter::*;
mod instruments;
mod salt_operations;
mod test_tower;
pub use salt_operations::FLAME_ASSUMPTIONS;
pub mod mercury;
pub mod metallurgy;
pub mod model;
pub mod nitric;
pub mod nuclear;
pub mod organic;
pub mod patio;
pub mod petroleum;
pub mod preheater;
pub mod provisions;
pub mod resin;
pub mod rubber;
pub mod salt_lake;
pub mod samples;
pub mod soap;
pub mod sulfuric_acid;
pub mod tin;
pub mod zinc;

use chemifacta_core::{
    aqueous::{AqueousInput, SolverOptions, equilibrate},
    units::{Pressure, Temperature, Volume},
};
use chemistry::{
    Chemistry, REFERENCE_K, WATER_MOLAR_KG, core_error, finite, from_mixture, nonnegative,
};
pub use model::*;
use thiserror::Error;

/// Manifest tag of the CH1c-1 sulfuric-acid apparatus (replay selects it).
pub const SULFURIC_MODEL_TAG: &str = "CH1a-sulfur-aqueous-ideal-298.15K";

/// The finite bench stocks whose running out is told to the player in its
/// own words (R3b.1), instead of the common "invalid input" sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stock {
    Lime,
    BoilerWater,
}

impl std::fmt::Display for Stock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Stock::Lime => "lime",
            Stock::BoilerWater => "boiler water",
        })
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum LabError {
    #[error("invalid laboratory input: {0}")]
    Invalid(String),
    #[error("finite {0} stock insufficient")]
    InsufficientStock(Stock),
    #[error("container does not exist: {0}")]
    MissingVessel(String),
    #[error("instrument or heater does not exist: {0}")]
    MissingEquipment(String),
    #[error("container {vessel} capacity exceeded: {volume_m3} m3 > {capacity_m3} m3")]
    Capacity {
        vessel: String,
        volume_m3: f64,
        capacity_m3: f64,
    },
    #[error(
        "container {vessel} temperature {temperature_k} K outside thermal model/material limits"
    )]
    Temperature { vessel: String, temperature_k: f64 },
    #[error("chemistry data/model error: {0}")]
    Chemistry(String),
    #[error("element, charge or heat conservation failed: {0}")]
    Conservation(String),
    #[error("replay model/data mismatch or step divergence: {0}")]
    Replay(String),
}

/// True state is backend-only. Use StepResult::player_view for M5 presentation.
#[derive(Clone)]
pub struct Lab {
    formation_offset_j: f64,
    brine_mode: bool,
    /// CH1c-1 apparatus: brine caloric proxy + CH1a aqueous speciation.
    sulfuric_mode: bool,
    /// MET1b-1 apparatus: brine caloric proxy, lots, PHREEQC iron speciation.
    metallurgy_mode: bool,
    /// CER1b-1 glass bench (lots as the metallurgy bench, glass operations).
    glass_mode: bool,
    /// CER1b-2 lime bench (lots as the metallurgy bench, lime operations;
    /// specimens cure with the clock).
    lime_mode: bool,
    /// GEO1d porcelain bench (lots as the metallurgy bench, porcelain operations).
    porcelain_mode: bool,
    /// FAT1b soap bench (lots as the metallurgy bench, soap operations).
    soap_mode: bool,
    /// ACID2b acid and fertilizer bench (HCl absorption, superphosphate,
    /// ammonium sulfate, phosphorus gravimetric analysis, acid titration).
    fertilizer_mode: bool,
    /// ELEC1b electrochemistry bench (Daniell cells, series/parallel banks,
    /// water electrolysis, copper coulometer, voltmeter/ammeter/gas burette).
    electro_mode: bool,
    /// ORG1c organic bench (coal-tar cuts and the ethanol-water still; retort
    /// tars as metallurgy lots, distillates as organic lots).
    organic_mode: bool,
    /// ORG1d dyeing bench (cloth samples; reagents and baths as organic
    /// lots).
    dyeing_mode: bool,
    /// ELEC2b salt cell, its analyses and the bleaching chamber (on the
    /// electrochemistry bench).
    chlor_alkali_mode: bool,
    /// ELEC3b copper refining cell and its analyses (on the electrochemistry
    /// bench).
    copper_refining_mode: bool,
    /// ADV1b lead-acid accumulator (on the electrochemistry bench).
    lead_acid_mode: bool,
    /// ADV1f: the Leclanche dry cell.
    leclanche_mode: bool,
    /// ADV1f-2: the nickel furnaces and the nickel-iron cell.
    nickel_mode: bool,
    /// ELEC4b aluminium cell (on the electrochemistry bench).
    aluminium_mode: bool,
    /// ELEC4d Bayer process (on the electrochemistry bench).
    bayer_mode: bool,
    /// ELEC4e anodes and fluorides of the aluminium cell.
    potmaterials_mode: bool,
    /// NUC1b.1 radiation bench (decay, detectors, counting).
    nuclear_mode: bool,
    /// ADV1c photographic bench (on the electrochemistry bench).
    photo_mode: bool,
    /// ADV1f-3 bromine and dry-plate bench (on the photographic bench).
    dry_plate_mode: bool,
    /// ADV1f-4 cuprous oxide bench (on the electrochemistry bench).
    cuprous_mode: bool,
    /// FERM3 provisions bench (on the dry-plate bench).
    provisions_mode: bool,
    silicon_mode: bool,
    /// MET2a wet copper tank and its analyses (on the electrochemistry bench).
    copper_wet_mode: bool,
    /// MET2b copper fire-refining hearth (the wet copper bench's too).
    copper_fire_mode: bool,
    /// HP1b high-pressure gas and ammonia synthesis bench.
    high_pressure_mode: bool,
    /// HP1f coal synthesis gas (the high-pressure bench's operations too).
    coal_gas_mode: bool,
    /// HP1f-2a air separation (the coal gas bench's operations too).
    air_mode: bool,
    /// HP1f-2b coke-oven gas cryogenic separation (the air bench's operations
    /// too).
    coke_oven_mode: bool,
    /// HP1e nitric acid bench.
    nitric_mode: bool,
    /// PET1c petroleum bench (crude and retort oils, rock, treatments).
    petroleum_mode: bool,
    /// POLY1b rubber bench (latex, cures and the sulphur determination).
    rubber_mode: bool,
    /// POLY1c resin bench (wood distillation, Bakelite and casein plastic).
    resin_mode: bool,
    /// POLY1d cellulose bench (pulping, CS2, viscose and cuprammonium rayon).
    cellulose_mode: bool,
    /// FERM1 sugar, starch and fermentation bench.
    ferm_mode: bool,
    /// FERM2 medicinal-chemicals bench.
    pharma_mode: bool,
    food_mode: bool,
    equilibrium_settings: std::collections::BTreeMap<String, EquilibriumSettings>,
    chemistry: Chemistry,
    initial: Bench,
    state: Bench,
    seed: u64,
    rng: u64,
    steps: Vec<RecordedStep>,
    manifest: ModelManifest,
}

impl Lab {
    /// Initialization does not secretly run reactions, consume RNG, or change T.
    /// Initial compositions may be un-equilibrated until Mix/Advance is called.
    pub fn new(mut bench: Bench, seed: u64) -> Result<Self, LabError> {
        Self::initialize(&mut bench, seed, false, false)
    }

    /// Opt-in M3c molal equilibrium; see M3c.md for the caloric approximation.
    /// Existing new()/record()/replay() signatures and M3b behavior are retained.
    pub fn new_brine(mut bench: Bench, seed: u64) -> Result<Self, LabError> {
        Self::initialize(&mut bench, seed, true, false)
    }

    /// CH1c-1 sulfuric-acid apparatus (bell jar, precipitate check, NaOH
    /// titration, pilot lead chamber, absorber test). Water equilibria use the
    /// CH1a ideal aqueous model at 298.15 K; heat uses the M3c proxy.
    pub fn new_sulfuric(mut bench: Bench, seed: u64) -> Result<Self, LabError> {
        Self::initialize(&mut bench, seed, true, true)
    }

    fn initialize(
        bench: &mut Bench,
        seed: u64,
        brine_mode: bool,
        sulfuric_mode: bool,
    ) -> Result<Self, LabError> {
        let mut chemistry = Chemistry::builtin()?;
        chemistry.brine_mode = brine_mode;
        for v in bench.vessels.values_mut() {
            v.inventory = chemistry.normalize(&v.inventory)?;
            // Deserialized pH is not trusted as a measurement truth source.
            v.equilibrium_ph = None;
        }
        bench.escaped = chemistry.normalize(&bench.escaped)?;
        let mut manifest = chemistry.manifest();
        if brine_mode {
            manifest.model_version = "chemifacta-lab/0.1.0/model-2-brine".into();
            manifest
                .models
                .retain(|m| m != "M2-ideal-aqueous-298.15K-1bar");
            manifest
                .models
                .push("M3a-molal-auto-Ideal-Davies-Pitzer".into());
            manifest.models.push("M3c-brine-caloric-proxy".into());
        }
        if sulfuric_mode {
            manifest.model_version = "chemifacta-lab/0.1.0/model-3-sulfuric".into();
            manifest.models.push(SULFURIC_MODEL_TAG.into());
            manifest.models.push(sulfuric_acid::data_fingerprint()?);
        }
        let lab = Self {
            chemistry,
            initial: bench.clone(),
            state: bench.clone(),
            brine_mode,
            sulfuric_mode,
            metallurgy_mode: false,
            glass_mode: false,
            lime_mode: false,
            porcelain_mode: false,
            soap_mode: false,
            fertilizer_mode: false,
            electro_mode: false,
            organic_mode: false,
            dyeing_mode: false,
            chlor_alkali_mode: false,
            copper_refining_mode: false,
            lead_acid_mode: false,
            leclanche_mode: false,
            nickel_mode: false,
            aluminium_mode: false,
            bayer_mode: false,
            potmaterials_mode: false,
            nuclear_mode: false,
            photo_mode: false,
            dry_plate_mode: false,
            cuprous_mode: false,
            provisions_mode: false,
            silicon_mode: false,
            copper_wet_mode: false,
            copper_fire_mode: false,
            high_pressure_mode: false,
            coal_gas_mode: false,
            air_mode: false,
            coke_oven_mode: false,
            nitric_mode: false,
            petroleum_mode: false,
            rubber_mode: false,
            resin_mode: false,
            cellulose_mode: false,
            ferm_mode: false,
            pharma_mode: false,
            food_mode: false,
            formation_offset_j: 0.0,
            equilibrium_settings: Default::default(),
            seed,
            rng: seed,
            steps: Vec::new(),
            manifest,
        };
        lab.validate(&lab.state)?;
        Ok(lab)
    }

    pub fn state(&self) -> &Bench {
        &self.state
    }
    pub fn manifest(&self) -> &ModelManifest {
        &self.manifest
    }
    pub fn totals(&self) -> Result<ConservedTotals, LabError> {
        self.chemistry.totals(&self.state)
    }

    /// Signed cumulative CO2 input. The external atmosphere changes by -n.
    /// Vessel totals alone are intentionally open when gas exchange is enabled.
    pub fn atmosphere_co2_exchange_mol(&self) -> f64 {
        self.steps
            .iter()
            .flat_map(|s| &s.result.warnings)
            .filter_map(|w| {
                if let Warning::EquilibriumEvaluation(e) = w {
                    Some(e.co2_exchange_mol)
                } else {
                    None
                }
            })
            .sum()
    }

    pub fn record(&self) -> ExperimentRecord {
        ExperimentRecord {
            initial: self.initial.clone(),
            seed: self.seed,
            manifest: self.manifest.clone(),
            steps: self.steps.clone(),
            final_state: self.state.clone(),
        }
    }

    /// Errors roll back material, temperature, clock, RNG, and history together.
    pub fn execute(&mut self, operation: Operation) -> Result<StepResult, LabError> {
        let mut next = self.state.clone();
        let mut rng = self.rng;
        let before = self.chemistry.totals(&next)?;
        let initial_h = self.chemistry.bench_enthalpy(&next)? + self.formation_offset_j;
        let mut result = StepResult {
            time_s: next.elapsed_s,
            measurements: Vec::new(),
            indicator: None,
            observations: Vec::new(),
            warnings: vec![
                Warning::ConstantCpLocalApproximation,
                Warning::ApparatusParametersAssumed,
                Warning::AdditiveVolumeAndSolidDensityApproximation,
                Warning::GasReactionsNotModeled,
            ],
            heat: HeatLedger {
                before_j: initial_h,
                ..HeatLedger::default()
            },
            before: before.clone(),
            after: before,
        };
        if self.brine_mode {
            result
                .warnings
                .retain(|w| *w != Warning::GasReactionsNotModeled);
            for vessel in next.vessels.values() {
                if self.chemistry.water_mol(&vessel.inventory)? == 0.0
                    && vessel.inventory.iter().any(|a| a.phase == Phase::Aqueous)
                {
                    result.warnings.push(Warning::DryResidueCaloricProxy);
                    result
                        .warnings
                        .push(Warning::DryResidueSpeciationUnavailable);
                }
                let missing_species = self.chemistry.missing_caloric_data(&vessel.inventory)?;
                if !missing_species.is_empty() || !(288.15..=308.15).contains(&vessel.temperature_k)
                {
                    result
                        .warnings
                        .push(Warning::UncalibratedBrineCaloricProxy { missing_species });
                    result.warnings.push(Warning::ReactionHeatUnevaluated);
                }
            }
        }
        self.apply(&mut next, &operation, &mut result, &mut rng)?;
        self.cure_to_clock(&mut next, &mut result)?;
        self.validate(&next)?;
        result.after = self.chemistry.totals(&next)?;
        let mut expected = result.before.clone();
        let mut formation_delta = 0.0;
        for warning in &result.warnings {
            if let Warning::EquilibriumEvaluation(e) = warning {
                *expected.elements_mol.entry("C".into()).or_default() += e.co2_exchange_mol;
                *expected.elements_mol.entry("O".into()).or_default() += 2.0 * e.co2_exchange_mol;
                formation_delta += e.reaction_enthalpy_change_j.unwrap_or(0.0);
            }
            // The bell jar's air is the room's: the bench exchanges elements
            // with it, like the CO2 exchange above.
            if let Warning::SulfuricAcid(e) = warning
                && let Some(exchange) = e.atmosphere_exchange()
            {
                for (element, n) in exchange {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // MET1b-1 furnace air, off-gas, digestion gases and ignition water.
            if let Warning::Metallurgy(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // CER1b-1 melt: CO2 and steam leave to the room.
            if let Warning::Glass(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // GEO1d firing: steam and carbon dioxide leave to the room.
            if let Warning::Porcelain(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // CER1b-2 burn and curing: CO2 and water with the room and bath.
            if let Warning::Lime(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // FAT1b: CO2 off the kettle, titration samples to the drain.
            if let Warning::Soap(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // ACID2b gases leaving to the hood/room and analytical aliquots
            // or filtrates leaving to the drain.
            if let Warning::Fertilizer(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // ELEC1b vented H2/O2 electrolysis gas leaving to hood when uncollected.
            if let Warning::Electro(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // ORG1c vapour lost uncondensed from the still.
            if let Warning::Organic(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // HP1b gas samples consumed by the analyses.
            if let Warning::HighPressure(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // HP1e room air drawn in; samples and gas leaving.
            if let Warning::Nitric(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // POLY1b samples burnt in the sulphur determination.
            if let Warning::Rubber(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // POLY1c external process reagents fed in multi-step synthesis.
            if let Warning::Resin(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // POLY1d external process reagents/air fed in pulping, CS2 and spinning.
            if let Warning::Cellulose(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // FERM1 water, acid, chalk and air fed to a juice, mash or vinegar.
            if let Warning::Ferm(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // FERM2 alkali, acid, water, carbon dioxide and vessel iron fed to a bench lot.
            if let Warning::Pharma(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // FERM2-2 water, lime-gas, air and wash water fed to a sugar-house lot.
            if let Warning::Food(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
            // PET1c samples brought in, still and retort gas and burnt oil.
            if let Warning::Petroleum(e) = warning {
                for (element, n) in e.atmosphere_exchange() {
                    *expected.elements_mol.entry(element.clone()).or_default() += n;
                }
            }
        }
        check_conservation(&expected, &result.after, self.brine_mode)?;
        let heat = &mut result.heat;
        heat.after_j =
            self.chemistry.bench_enthalpy(&next)? + self.formation_offset_j + formation_delta;
        heat.residual_j = heat.after_j
            - heat.before_j
            - heat.heater_j
            - heat.ambient_j
            - heat.bath_j
            - heat.external_evaporation_j;
        finite(heat.residual_j, "heat residual")?;
        // Absolute formation enthalpies can be large; account for cancellation.
        if heat.residual_j.abs() > 2e-6 + 2e-12 * initial_h.abs().max(heat.after_j.abs()) {
            return Err(LabError::Conservation(format!(
                "heat residual {} J",
                heat.residual_j
            )));
        }
        result.time_s = next.elapsed_s;
        if let Operation::ConfigureEquilibrium { vessel, settings } = &operation {
            self.equilibrium_settings
                .insert(vessel.clone(), settings.clone());
        }
        self.steps.push(RecordedStep {
            operation,
            result: result.clone(),
        });
        self.state = next;
        self.formation_offset_j += formation_delta;
        self.rng = rng;
        Ok(result)
    }

    /// Replay compares every result and final state; serializer must preserve f64
    /// round trips. Same build/CPU is the scope of bit reproducibility.
    /// RT1b-2: the laboratory after the first `steps` recorded operations,
    /// re-executed and compared one by one (no final-state check). Archived
    /// recovery records, which do not replay step by step, are refused.
    pub fn replay_prefix(record: &ExperimentRecord, steps: usize) -> Result<Self, LabError> {
        let mut lab = Self::for_record(record)?;
        if steps > record.steps.len() {
            return Err(LabError::Replay("prefix length".into()));
        }
        for (index, step) in record.steps[..steps].iter().enumerate() {
            let actual = lab.execute(step.operation.clone())?;
            if actual != step.result {
                return Err(LabError::Replay(format!("step {index}")));
            }
        }
        Ok(lab)
    }

    fn for_record(record: &ExperimentRecord) -> Result<Self, LabError> {
        // MET1c: the metallurgy bench too (as `replay`), so research work can
        // replay a prefix of its record.
        let mut lab = if record
            .manifest
            .models
            .iter()
            .any(|x| x == copper_panel::MODEL_TAG)
        {
            Self::new_elec_copper_panel(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == pharma::MODEL_TAG)
        {
            Self::new_pharma(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == food::MODEL_TAG) {
            Self::new_food(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == fermentation::MODEL_TAG)
        {
            Self::new_ferm(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == resin::MODEL_TAG) {
            Self::new_resin(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == cellulose::MODEL_TAG)
        {
            Self::new_cellulose(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == rubber::MODEL_TAG)
        {
            Self::new_rubber(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == petroleum::MODEL_TAG)
        {
            Self::new_petroleum(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == nitric::MODEL_TAG)
        {
            Self::new_nitric(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == coke_oven::MODEL_TAG)
        {
            Self::new_coke_oven(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == air_separation::MODEL_TAG)
        {
            Self::new_air_separation(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == coal_gas::MODEL_TAG)
        {
            Self::new_coal_gas(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == high_pressure::MODEL_TAG)
        {
            Self::new_high_pressure(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == dyeing::MODEL_TAG)
        {
            Self::new_dyeing(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == organic::MODEL_TAG)
        {
            Self::new_organic(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == lead_acid::MODEL_TAG)
        {
            Self::new_lead_acid(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == leclanche::MODEL_TAG)
        {
            Self::new_leclanche(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == nickel::MODEL_TAG)
        {
            Self::new_nickel(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == aluminium::MODEL_TAG)
        {
            Self::new_aluminium(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == bayer::MODEL_TAG) {
            Self::new_bayer(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == potmaterials::MODEL_TAG)
        {
            Self::new_potmaterials(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == nuclear::MODEL_TAG)
        {
            Self::new_nuclear(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == silicon::MODEL_TAG)
        {
            Self::new_silicon(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == cuprous::MODEL_TAG)
        {
            Self::new_cuprous(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == provisions::MODEL_TAG)
        {
            // Asked before the dry-plate tag, which this bench carries too.
            Self::new_provisions(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == dry_plate::MODEL_TAG)
        {
            // Asked before the photographic tag, which this bench carries too.
            Self::new_dry_plate(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == photo::MODEL_TAG) {
            Self::new_photo(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == copper_refining::MODEL_TAG)
        {
            Self::new_copper_refining(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == copper_fire::MODEL_TAG)
        {
            Self::new_copper_fire(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == copper_wet::MODEL_TAG)
        {
            Self::new_copper_wet(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == chlor_alkali::MODEL_TAG)
        {
            Self::new_chlor_alkali(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == electro::MODEL_TAG)
        {
            Self::new_electro(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == soap::MODEL_TAG) {
            Self::new_soap(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == fertilizer::MODEL_TAG)
        {
            Self::new_fertilizer(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == porcelain::MODEL_TAG)
        {
            Self::new_porcelain(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == lime::MODEL_TAG) {
            Self::new_lime(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == glass::MODEL_TAG) {
            Self::new_glass(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == metallurgy::MODEL_TAG)
        {
            Self::new_metallurgy(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == brine_purification::MODEL_TAG)
        {
            Self::new_brine_purification(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|m| m == SULFURIC_MODEL_TAG)
        {
            Self::new_sulfuric(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|m| m == "M3c-brine-caloric-proxy")
        {
            Self::new_brine(record.initial.clone(), record.seed)?
        } else {
            Self::new(record.initial.clone(), record.seed)?
        };
        if record.manifest != lab.manifest
            && !petroleum::adopt_earlier_data(&mut lab.manifest, &record.manifest)
        {
            return Err(LabError::Replay("model manifest".into()));
        }
        Ok(lab)
    }

    pub fn replay(record: &ExperimentRecord) -> Result<Self, LabError> {
        let mut lab = if record
            .manifest
            .models
            .iter()
            .any(|x| x == copper_panel::MODEL_TAG)
        {
            Self::new_elec_copper_panel(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == pharma::MODEL_TAG)
        {
            Self::new_pharma(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == food::MODEL_TAG) {
            Self::new_food(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == fermentation::MODEL_TAG)
        {
            Self::new_ferm(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == resin::MODEL_TAG) {
            Self::new_resin(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == cellulose::MODEL_TAG)
        {
            Self::new_cellulose(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == rubber::MODEL_TAG)
        {
            Self::new_rubber(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == petroleum::MODEL_TAG)
        {
            Self::new_petroleum(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == nitric::MODEL_TAG)
        {
            Self::new_nitric(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == coke_oven::MODEL_TAG)
        {
            Self::new_coke_oven(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == air_separation::MODEL_TAG)
        {
            Self::new_air_separation(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == coal_gas::MODEL_TAG)
        {
            Self::new_coal_gas(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == high_pressure::MODEL_TAG)
        {
            Self::new_high_pressure(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == dyeing::MODEL_TAG)
        {
            Self::new_dyeing(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == organic::MODEL_TAG)
        {
            Self::new_organic(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == lead_acid::MODEL_TAG)
        {
            Self::new_lead_acid(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == leclanche::MODEL_TAG)
        {
            Self::new_leclanche(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == nickel::MODEL_TAG)
        {
            Self::new_nickel(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == aluminium::MODEL_TAG)
        {
            Self::new_aluminium(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == bayer::MODEL_TAG) {
            Self::new_bayer(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == potmaterials::MODEL_TAG)
        {
            Self::new_potmaterials(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == nuclear::MODEL_TAG)
        {
            Self::new_nuclear(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == silicon::MODEL_TAG)
        {
            Self::new_silicon(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == cuprous::MODEL_TAG)
        {
            Self::new_cuprous(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == provisions::MODEL_TAG)
        {
            // Asked before the dry-plate tag, which this bench carries too.
            Self::new_provisions(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == dry_plate::MODEL_TAG)
        {
            // Asked before the photographic tag, which this bench carries too.
            Self::new_dry_plate(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == photo::MODEL_TAG) {
            Self::new_photo(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == copper_refining::MODEL_TAG)
        {
            Self::new_copper_refining(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == copper_fire::MODEL_TAG)
        {
            Self::new_copper_fire(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == copper_wet::MODEL_TAG)
        {
            Self::new_copper_wet(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == chlor_alkali::MODEL_TAG)
        {
            Self::new_chlor_alkali(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == electro::MODEL_TAG)
        {
            Self::new_electro(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == soap::MODEL_TAG) {
            Self::new_soap(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == fertilizer::MODEL_TAG)
        {
            Self::new_fertilizer(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == porcelain::MODEL_TAG)
        {
            Self::new_porcelain(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == lime::MODEL_TAG) {
            Self::new_lime(record.initial.clone(), record.seed)?
        } else if record.manifest.models.iter().any(|x| x == glass::MODEL_TAG) {
            Self::new_glass(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == metallurgy::MODEL_TAG)
        {
            Self::new_metallurgy(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|x| x == brine_purification::MODEL_TAG)
        {
            Self::new_brine_purification(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|m| m == SULFURIC_MODEL_TAG)
        {
            Self::new_sulfuric(record.initial.clone(), record.seed)?
        } else if record
            .manifest
            .models
            .iter()
            .any(|m| m == "M3c-brine-caloric-proxy")
        {
            Self::new_brine(record.initial.clone(), record.seed)?
        } else {
            Self::new(record.initial.clone(), record.seed)?
        };
        if record.manifest != lab.manifest
            && !petroleum::adopt_earlier_data(&mut lab.manifest, &record.manifest)
        {
            return Err(LabError::Replay("model manifest".into()));
        }
        // PROC4 / R3d change physical recovery predictions, not historical
        // readings. Older records lack the current `"R3d:"` model marker (or
        // the PROC4 lime quality marker). Validate their saved balances and
        // retain the archived observations verbatim, rather than replaying a
        // later column solver and substituting new readings. This is archival
        // validation, not current-model replay; post-R3d records replay
        // strictly step-by-step.
        let archived_recovery = record.steps.iter().any(|s| {
            s.result.warnings.iter().any(|w| {
                matches!(
                    w,
                    Warning::AmmoniaRecovery(e)
                        if (e.lime_model_quality.is_none()
                            && e.warnings.iter().any(|x| {
                                !x.starts_with("PROC4:") && x.contains("lime dissolution kinetics")
                            }))
                            || !e.warnings.iter().any(|x| x.starts_with("R3d:"))
                )
            })
        });
        if archived_recovery {
            lab.validate(&record.final_state)?;
            let mut previous = lab.chemistry.totals(&record.initial)?;
            let mut time = record.initial.elapsed_s;
            let mut previous_heat = lab.chemistry.bench_enthalpy(&lab.state)?;
            let mut draws = 0_u64;
            for step in &record.steps {
                check_conservation(&previous, &step.result.before, lab.brine_mode)?;
                let mut expected = step.result.before.clone();
                for w in &step.result.warnings {
                    if let Warning::EquilibriumEvaluation(e) = w {
                        *expected.elements_mol.entry("C".into()).or_default() += e.co2_exchange_mol;
                        *expected.elements_mol.entry("O".into()).or_default() +=
                            2.0 * e.co2_exchange_mol;
                    }
                    if let Warning::SulfuricAcid(e) = w
                        && let Some(exchange) = e.atmosphere_exchange()
                    {
                        for (element, n) in exchange {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Metallurgy(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Glass(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Porcelain(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Lime(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Soap(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Fertilizer(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Electro(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Organic(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::HighPressure(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Nitric(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Rubber(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Resin(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Cellulose(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Ferm(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Pharma(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Food(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                    if let Warning::Petroleum(e) = w {
                        for (element, n) in e.atmosphere_exchange() {
                            *expected.elements_mol.entry(element.clone()).or_default() += n;
                        }
                    }
                }
                check_conservation(&expected, &step.result.after, lab.brine_mode)?;
                let heat = &step.result.heat;
                let residual = heat.after_j
                    - heat.before_j
                    - heat.heater_j
                    - heat.ambient_j
                    - heat.bath_j
                    - heat.external_evaporation_j;
                if !residual.is_finite()
                    || residual.abs() > 2e-6 + 2e-12 * heat.after_j.abs().max(heat.before_j.abs())
                    || (heat.before_j - previous_heat).abs() > 2e-6 + 2e-12 * previous_heat.abs()
                    || !step.result.time_s.is_finite()
                    || step.result.time_s < time
                {
                    return Err(LabError::Replay("archived lime balance/time".into()));
                }
                for m in &step.result.measurements {
                    if !m.value.is_finite() || !m.maximum_error.is_finite() || m.maximum_error < 0.0
                    {
                        return Err(LabError::Replay("archived lime reading".into()));
                    }
                    // Every direct instrument reading consumes exactly one
                    // SplitMix draw, including zero noise; derived readings
                    // have resolution 0 and consume none.
                    draws += u64::from(m.resolution > 0.0);
                }
                previous = step.result.after.clone();
                previous_heat = heat.after_j;
                time = step.result.time_s;
                if let Operation::ConfigureEquilibrium { vessel, settings } = &step.operation {
                    lab.equilibrium_settings
                        .insert(vessel.clone(), settings.clone());
                }
            }
            check_conservation(
                &previous,
                &lab.chemistry.totals(&record.final_state)?,
                lab.brine_mode,
            )?;
            if time != record.final_state.elapsed_s {
                return Err(LabError::Replay("archived lime final time".into()));
            }
            lab.state = record.final_state.clone();
            lab.steps = record.steps.clone();
            lab.rng = record
                .seed
                .wrapping_add(0x9e3779b97f4a7c15_u64.wrapping_mul(draws));
            if let Some(s) = record.steps.last() {
                lab.formation_offset_j =
                    s.result.heat.after_j - lab.chemistry.bench_enthalpy(&lab.state)?;
            }
            return Ok(lab);
        }
        for (index, step) in record.steps.iter().enumerate() {
            let actual = lab.execute(step.operation.clone())?;
            if actual != step.result {
                return Err(LabError::Replay(format!("step {index}")));
            }
        }
        if lab.state != record.final_state {
            return Err(LabError::Replay("final state".into()));
        }
        Ok(lab)
    }

    fn vessel<'a>(&self, bench: &'a Bench, id: &str) -> Result<&'a Vessel, LabError> {
        bench
            .vessels
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))
    }

    fn validate(&self, bench: &Bench) -> Result<(), LabError> {
        self.temperature_range(
            "ambient",
            bench.ambient_temperature_k,
            if self.brine_mode { 500.0 } else { 308.15 },
        )?;
        nonnegative(bench.elapsed_s, "elapsed seconds")?;
        finite(bench.escaped_enthalpy_j, "escaped enthalpy")?;
        // Escaped phase inventory is a material sink, not an active gas reactor.
        for a in &bench.escaped {
            if a.phase != Phase::Gas
                || self.chemistry.species(&a.formula, a.phase)?
                    != self.chemistry.species("H2O", Phase::Gas)?
                    && !(self.brine_mode
                        && (self.chemistry.species(&a.formula, a.phase)?
                            == self.chemistry.species("NH3", Phase::Gas)?
                            // R3: lime-free distillation without a gas wash.
                            || self.chemistry.species(&a.formula, a.phase)?
                                == self.chemistry.species("CO2", Phase::Gas)?))
            {
                return Err(LabError::Invalid(
                    "escaped inventory only supports water vapor".into(),
                ));
            }
        }
        for (id, v) in &bench.vessels {
            if id.is_empty() {
                return Err(LabError::Invalid("empty vessel ID".into()));
            }
            if nonnegative(v.spec.capacity_m3, "capacity")? == 0.0
                || nonnegative(v.spec.heat_capacity_j_per_k, "apparatus heat capacity")? == 0.0
            {
                return Err(LabError::Invalid(
                    "capacity and apparatus heat capacity must be positive".into(),
                ));
            }
            nonnegative(v.spec.tare_kg, "tare mass")?;
            nonnegative(v.spec.ambient_conductance_w_per_k, "conductance")?;
            finite(v.spec.maximum_temperature_k, "material temperature limit")?;
            if v.spec.maximum_temperature_k < if self.brine_mode { 200.0 } else { 288.15 } {
                return Err(LabError::Invalid(
                    "material temperature limit is below the model range".into(),
                ));
            }
            self.temperature_range(id, v.temperature_k, v.spec.maximum_temperature_k)?;
            if let Some(t) = v.bath_k {
                self.temperature_range(id, t, v.spec.maximum_temperature_k)?;
                if t != v.temperature_k {
                    return Err(LabError::Invalid(
                        "bath and vessel temperature differ".into(),
                    ));
                }
            }
            if v.inventory.iter().any(|a| a.phase == Phase::Gas) {
                return Err(LabError::Invalid(
                    "open LAB vessels do not retain gas; gas reactions unsupported".into(),
                ));
            }
            for a in v.inventory.iter().filter(|a| a.phase == Phase::Liquid) {
                if self.chemistry.species(&a.formula, a.phase)?
                    != self.chemistry.species("H2O", Phase::Liquid)?
                {
                    return Err(LabError::Invalid("only water solvent is supported".into()));
                }
            }
            let volume = self.chemistry.occupied_volume(&v.inventory)?;
            if volume > v.spec.capacity_m3 {
                return Err(LabError::Capacity {
                    vessel: id.clone(),
                    volume_m3: volume,
                    capacity_m3: v.spec.capacity_m3,
                });
            }
            let cp = self.chemistry.cp(&v.inventory)? + v.spec.heat_capacity_j_per_k;
            if finite(cp, "heat capacity")? <= 0.0 {
                return Err(LabError::Invalid("nonpositive total heat capacity".into()));
            }
            self.chemistry.enthalpy(&v.inventory, v.temperature_k)?;
        }
        for i in bench.instruments.values() {
            instruments::validate(i)?;
        }
        for h in bench.heaters.values() {
            nonnegative(h.maximum_power_w, "maximum heater power")?;
            nonnegative(h.power_w, "heater power")?;
            fraction(h.evaporation_fraction)?;
            if h.power_w > h.maximum_power_w {
                return Err(LabError::Invalid("heater exceeds rated power".into()));
            }
            if let Some(id) = &h.vessel {
                self.vessel(bench, id)?;
            } else if h.power_w != 0.0 {
                return Err(LabError::Invalid("powered heater has no vessel".into()));
            }
        }
        for cell in bench.electro_cells.values() {
            cell.validate(&self.chemistry.elements)
                .map_err(|e| LabError::Invalid(e.to_string()))?;
        }
        if !bench.dye_samples.is_empty() {
            let ledger = organic::ledger()?;
            for (id, cloth) in &bench.dye_samples {
                if id.is_empty()
                    || bench.organic_lots.contains_key(id)
                    || bench.lots.contains_key(id)
                    || bench.vessels.contains_key(id)
                {
                    return Err(LabError::Invalid("cloth container ID".into()));
                }
                cloth
                    .validate(&ledger, &self.chemistry.elements)
                    .map_err(dyeing::dye_error)?;
            }
        }
        if !bench.organic_lots.is_empty() {
            let ledger = organic::ledger()?;
            for (id, lot) in &bench.organic_lots {
                if id.is_empty() || bench.lots.contains_key(id) || bench.vessels.contains_key(id) {
                    return Err(LabError::Invalid("organic lot container ID".into()));
                }
                lot.validate(&ledger, &self.chemistry.elements)
                    .map_err(|e| LabError::Invalid(e.to_string()))?;
            }
        }
        if !bench.nitric_gases.is_empty() {
            for (id, gas) in &bench.nitric_gases {
                if id.is_empty()
                    || bench.lots.contains_key(id)
                    || bench.organic_lots.contains_key(id)
                    || bench.vessels.contains_key(id)
                    || bench.pressure_gases.contains_key(id)
                    || gas.amounts.validate().is_err()
                    || !(gas.temperature_k.is_finite() && gas.temperature_k > 0.0)
                {
                    return Err(LabError::Invalid("gas jar".into()));
                }
            }
        }
        if !bench.pressure_gases.is_empty() {
            for (id, gas) in &bench.pressure_gases {
                if id.is_empty()
                    || bench.lots.contains_key(id)
                    || bench.organic_lots.contains_key(id)
                    || bench.vessels.contains_key(id)
                    || chemifacta_core::high_pressure::GasCharge::new(
                        gas.amounts,
                        gas.pressure_pa,
                        gas.temperature_k,
                    )
                    .is_err()
                {
                    return Err(LabError::Invalid("gas holder".into()));
                }
            }
        }
        for (id, lot) in &bench.petroleum_lots {
            if id.is_empty()
                || bench.lots.contains_key(id)
                || bench.organic_lots.contains_key(id)
                || bench.vessels.contains_key(id)
                || bench.petroleum_rocks.contains_key(id)
            {
                return Err(LabError::Invalid("oil container ID".into()));
            }
            lot.validate(&self.chemistry.elements)
                .map_err(petroleum::pet)?;
        }
        for (id, rock) in &bench.petroleum_rocks {
            if id.is_empty()
                || bench.lots.contains_key(id)
                || bench.organic_lots.contains_key(id)
                || bench.vessels.contains_key(id)
            {
                return Err(LabError::Invalid("rock container ID".into()));
            }
            rock.validate(&self.chemistry.elements)
                .map_err(petroleum::pet)?;
        }
        self.chemistry.totals(bench)?;
        Ok(())
    }

    fn apply(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        match op {
            Operation::Blank { of } => self.run_blank(b, of, r, rng)?,
            Operation::PurifyBrine {
                vessel,
                lime_stock,
                soda_stock,
                water_stock,
                sludge_vessel,
                settings,
            } => {
                self.purify_brine_batch(
                    b,
                    vessel,
                    lime_stock,
                    soda_stock,
                    water_stock,
                    sludge_vessel,
                    settings,
                    r,
                )?;
            }
            Operation::BurnInBellJar {
                sulfur_stock,
                nitre_stock,
                water_stock,
                jar,
                spoon,
                dish,
                sulfur_kg,
                nitre_kg,
                water_kg,
                seconds,
                temperature_k,
            } => {
                for (value, name) in [
                    (*sulfur_kg, "sulfur"),
                    (*nitre_kg, "nitre"),
                    (*water_kg, "jar water"),
                    (*seconds, "time"),
                ] {
                    nonnegative(value, name)?;
                }
                self.burn_in_bell_jar(
                    b,
                    [sulfur_stock, nitre_stock, water_stock],
                    jar,
                    spoon,
                    dish,
                    sulfuric_acid::BellJarConditions {
                        sulfur_g: sulfur_kg * 1e3,
                        nitre_g: nitre_kg * 1e3,
                        water_ml: water_kg * 1e3,
                        minutes: seconds / 60.0,
                        temperature_k: finite(*temperature_k, "jar temperature")?,
                        ..Default::default()
                    },
                    r,
                )?
            }
            Operation::TestSulfatePrecipitate {
                from,
                tube,
                barium,
                acid,
                aliquot_fraction,
                barium_m3,
                acid_m3,
            } => self.test_sulfate_precipitate(
                b,
                from,
                tube,
                barium,
                acid,
                *aliquot_fraction,
                *barium_m3,
                *acid_m3,
                r,
            )?,
            Operation::CalculateSulfateFraction {
                dish,
                titrant,
                titrant_mol_per_m3,
                sulfur_basis_kg,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
            } => {
                r.measurements.push(self.calculate_sulfate_fraction(
                    b,
                    dish,
                    titrant,
                    *titrant_mol_per_m3,
                    *sulfur_basis_kg,
                    *endpoint_tolerance_mol,
                    *endpoint_volume_m3,
                )?);
            }
            Operation::RunLeadChamberPilot { conditions } => {
                self.run_lead_chamber_pilot(b, conditions, r, rng)?
            }
            Operation::TestNitrousAbsorber { conditions } => {
                self.test_nitrous_absorber(b, conditions, r, rng)?
            }
            Operation::RunAmmoniaTestTower {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => self.test_ammonia_tower(
                b,
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
                true,
                r,
                rng,
            )?,
            Operation::RecoverAmmoniaPilot {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => {
                if conditions.contactor.is_some() || conditions.absorber.contactor.is_some() {
                    self.test_ammonia_tower(
                        b,
                        vessel,
                        lime_stock,
                        steam_stock,
                        absorber,
                        conditions,
                        false,
                        r,
                        rng,
                    )?;
                } else {
                    self.distill_ammonia(
                        b,
                        vessel,
                        lime_stock,
                        steam_stock,
                        absorber,
                        conditions,
                        false,
                        r,
                    )?;
                }
            }
            Operation::DistillAmmonia {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => {
                self.distill_ammonia(
                    b,
                    vessel,
                    lime_stock,
                    steam_stock,
                    absorber,
                    conditions,
                    true,
                    r,
                )?;
            }
            Operation::DistillWithoutLime {
                vessel,
                steam_stock,
                absorber,
                gas_wash,
                conditions,
            } => self.distill_sample(
                b,
                vessel,
                None,
                steam_stock,
                absorber,
                gas_wash.as_deref(),
                conditions,
                r,
            )?,
            Operation::DistillWithLime {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                gas_wash,
                lime_kg,
                conditions,
            } => self.distill_sample(
                b,
                vessel,
                Some((lime_stock, *lime_kg)),
                steam_stock,
                absorber,
                gas_wash.as_deref(),
                conditions,
                r,
            )?,
            Operation::CalculateAmmoniaAmount {
                absorber,
                titrant,
                initial_acid_mol,
                titrant_mol_per_m3,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
                sample_volume_m3,
            } => {
                r.measurements.push(self.calculate_ammonia_amount(
                    b,
                    absorber,
                    titrant,
                    *initial_acid_mol,
                    *titrant_mol_per_m3,
                    *endpoint_tolerance_mol,
                    *endpoint_volume_m3,
                    *sample_volume_m3,
                )?);
            }
            Operation::RunPreheaterPilot {
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
            } => self.run_preheater_pilot(
                b,
                vessel,
                lime_stock,
                steam_stock,
                absorber,
                conditions,
                r,
                rng,
            )?,
            Operation::CalculateAmmoniaRecovery {
                absorber,
                titrant,
                initial_ammonium_mol,
                initial_acid_mol,
                titrant_mol_per_m3,
                endpoint_tolerance_mol,
                endpoint_volume_m3,
            } => {
                r.measurements.push(self.calculate_ammonia_recovery(
                    b,
                    absorber,
                    titrant,
                    *initial_ammonium_mol,
                    *initial_acid_mol,
                    *titrant_mol_per_m3,
                    *endpoint_tolerance_mol,
                    *endpoint_volume_m3,
                )?);
            }
            Operation::SampleLot { from, to, mass_kg } => {
                self.sample_lot(b, from, to, *mass_kg, r, rng)?
            }
            Operation::ReceiveLot { to, lot } => self.receive_lot(b, to, lot, r)?,
            Operation::HandOverLot { from } => self.hand_over_lot(b, from, r)?,
            Operation::FireCrucible {
                charge,
                pack,
                product,
                pack_residue,
                settings,
                flux,
            } => self.fire_crucible(
                b,
                charge,
                pack.as_deref(),
                flux.as_deref(),
                product,
                pack_residue.as_deref(),
                settings,
                r,
            )?,
            Operation::FireLeadFurnace {
                charge,
                bullion,
                residue,
                dust,
                settings,
            } => self.fire_lead_furnace(b, charge, bullion, residue, dust, settings, r)?,
            Operation::AssayLead { sample, instrument } => {
                self.assay_lead_op(b, sample, instrument, r, rng)?
            }
            Operation::Cupel {
                charge,
                dore,
                litharge,
                hearth,
                settings,
            } => self.cupel_op(b, charge, dore, litharge, hearth, settings, r)?,
            Operation::ReduceLitharge {
                litharge,
                fuel,
                lead,
                residue,
                settings,
            } => self.reduce_litharge_op(b, litharge, fuel, lead, residue, settings, r)?,
            Operation::PattinsonStep {
                melt,
                crystals,
                enriched,
                skimmings,
                settings,
            } => self.pattinson_op(b, melt, crystals, enriched, skimmings, settings, r)?,
            Operation::CalcineTinOre {
                charge,
                product,
                settings,
            } => self.calcine_tin_op(b, charge, product, settings, r)?,
            Operation::SmeltTin {
                charge,
                fuel,
                metal,
                slag,
                settings,
            } => self.smelt_tin_op(b, charge, fuel, metal, slag, settings, r)?,
            Operation::SmeltTinSlag {
                slag,
                scrap,
                lime,
                fuel,
                metal,
                residue,
                settings,
            } => self.smelt_tin_slag_op(
                b,
                slag,
                scrap,
                lime.as_deref(),
                fuel,
                metal,
                residue,
                settings,
                r,
            )?,
            Operation::RefineTin {
                crude,
                refined,
                dross,
                settings,
            } => self.refine_tin_op(b, crude, refined, dross, settings, r)?,
            Operation::CastBronze {
                copper,
                tin,
                bronze,
                skimmings,
                settings,
            } => self.cast_bronze_op(b, copper, tin, bronze, skimmings, settings, r)?,
            Operation::DipTinplate {
                plate,
                pickle,
                tin,
                tinplate,
                liquor,
                settings,
            } => self.dip_tinplate_op(b, plate, pickle, tin, tinplate, liquor, settings, r)?,
            Operation::AssayTin { sample, instrument } => {
                self.assay_tin_op(b, sample, instrument, r, rng)?
            }
            Operation::RoastCinnabar {
                charge,
                quicksilver,
                soot,
                residue,
                settings,
            } => self.roast_cinnabar_op(b, charge, quicksilver, soot, residue, settings, r)?,
            Operation::AssayMercury { sample, instrument } => {
                self.assay_mercury_op(b, sample, instrument, r, rng)?
            }
            Operation::GrindEthiops {
                mercury,
                sulfur,
                ethiops,
            } => self.grind_ethiops_op(b, mercury, sulfur, ethiops, r)?,
            Operation::SublimeVermilion {
                ethiops,
                vermilion,
                quicksilver,
                residue,
                settings,
            } => {
                self.sublime_vermilion_op(b, ethiops, vermilion, quicksilver, residue, settings, r)?
            }
            Operation::PatioHeap {
                ore,
                salt,
                vitriol,
                mercury,
                amalgam,
                quicksilver,
                tailings,
                settings,
            } => self.patio_heap_op(
                b,
                ore,
                salt,
                vitriol,
                mercury,
                amalgam,
                quicksilver,
                tailings,
                settings,
                r,
            )?,
            Operation::DistilAmalgam {
                amalgam,
                quicksilver,
                silver,
                settings,
            } => self.distil_amalgam_op(b, amalgam, quicksilver, silver, settings, r)?,
            Operation::RoastZincOre {
                charge,
                product,
                settings,
            } => self.roast_zinc_op(b, charge, product, settings, r)?,
            Operation::DistilZinc {
                charge,
                fuel,
                spelter,
                blue_powder,
                residue,
                settings,
            } => {
                self.distil_zinc_op(b, charge, fuel, spelter, blue_powder, residue, settings, r)?
            }
            Operation::AssayZinc { sample, instrument } => {
                self.assay_zinc_op(b, sample, instrument, r, rng)?
            }
            Operation::ParkesDesilver {
                bullion,
                zinc,
                crust,
                lead,
            } => self.parkes_desilver_op(b, bullion, zinc, crust, lead, r)?,
            Operation::DistilZincCrust {
                crust,
                zinc,
                blue_powder,
                bullion,
                dross,
            } => self.distil_zinc_crust_op(b, crust, zinc, blue_powder, bullion, dross, r)?,
            Operation::DezincLead {
                lead,
                refined,
                skimmings,
            } => self.dezinc_lead_op(b, lead, refined, skimmings, r)?,
            Operation::FireCopperRoast {
                charge,
                calcine,
                settings,
            } => self.fire_copper_roast(b, charge, calcine, settings, r)?,
            Operation::FireCopperMatteFurnace {
                calcine,
                fluxes,
                matte,
                slag,
                settings,
            } => self.fire_copper_matte_furnace(b, calcine, fluxes, matte, slag, settings, r)?,
            Operation::BlowCopperConverter {
                matte,
                fluxes,
                blister,
                slag,
            } => self.blow_copper_converter(b, matte, fluxes, blister, slag, r)?,
            Operation::WeighLot { lot, instrument } => {
                self.weigh_lot(b, lot, instrument, r, rng)?
            }
            Operation::AddToBatch {
                from,
                batch,
                mass_kg,
            } => self.add_to_batch(b, from, batch, *mass_kg, r, rng)?,
            Operation::MeltBatch {
                batch,
                melt,
                settings,
            } => self.melt_batch(b, batch, melt, settings, r)?,
            Operation::FormGlass {
                melt,
                piece,
                temperature_k,
            } => self.form_glass(b, melt, piece, *temperature_k, r)?,
            Operation::AnnealGlass { piece, cooling } => {
                self.anneal_glass(b, piece, *cooling, r)?
            }
            Operation::ObserveGlass { lot } => self.observe_glass(b, lot, r)?,
            Operation::AddToBody {
                from,
                body,
                mass_kg,
            } => self.add_to_mix(
                b,
                from,
                body,
                chemifacta_core::porcelain::MATERIAL_BODY,
                *mass_kg,
                r,
                rng,
            )?,
            Operation::AddToGlaze {
                from,
                glaze,
                mass_kg,
            } => self.add_to_mix(
                b,
                from,
                glaze,
                chemifacta_core::porcelain::MATERIAL_GLAZE,
                *mass_kg,
                r,
                rng,
            )?,
            Operation::FireBody {
                body,
                piece,
                settings,
            } => self.fire_body(b, body, piece, settings, r)?,
            Operation::GlazePiece {
                piece,
                glaze,
                settings,
            } => self.glaze_piece(b, piece, glaze, settings, r)?,
            Operation::ObservePorcelain { lot } => self.observe_porcelain(b, lot, r)?,
            Operation::TestAbsorption { lot } => self.test_absorption(b, lot, r, rng)?,
            Operation::CalcineLot {
                charge,
                product,
                settings,
            } => self.calcine_lot(b, charge, product, settings, r)?,
            Operation::SlakeLime {
                lime,
                water,
                water_kg,
                product,
                settings,
            } => self.slake_lime(b, lime, water, *water_kg, product, settings, r)?,
            Operation::AddToMortar {
                from,
                mortar,
                mass_kg,
            } => self.add_to_mortar(b, from, mortar, *mass_kg, r, rng)?,
            Operation::MouldSpecimens {
                mortar,
                shape,
                count,
                demould_s,
                prefix,
            } => self.mould_specimens(b, mortar, shape, *count, *demould_s, prefix, r)?,
            Operation::CureSpecimens {
                specimens,
                curing,
                days,
            } => self.cure_specimens_op(b, specimens, curing, *days, r)?,
            Operation::ObserveLime { lot } => self.observe_lime(b, lot, r)?,
            Operation::TestStrength { specimen, mode } => {
                self.test_strength(b, specimen, *mode, r)?
            }
            Operation::AddToSoapPot { from, pot, mass_kg } => {
                self.add_to_soap_pot(b, from, pot, *mass_kg, r, rng)?
            }
            Operation::CausticizeLye {
                pot,
                lye,
                mud,
                settings,
            } => self.causticize_lye(b, pot, lye, mud, settings, r)?,
            Operation::SaponifyKettle { kettle, settings } => {
                self.saponify_kettle(b, kettle, settings, r)?
            }
            Operation::SaltOutSoap {
                kettle,
                salt,
                salt_kg,
                settings,
            } => self.salt_out_soap(b, kettle, salt, *salt_kg, settings, r, rng)?,
            Operation::TakeOutSoap {
                kettle,
                soap,
                spent_lye,
            } => self.take_out_soap(b, kettle, soap, spent_lye, r)?,
            Operation::DoseSoapSolution {
                bottle,
                solution,
                mass_kg,
            } => self.dose_soap_solution(b, bottle, solution, *mass_kg, r, rng)?,
            Operation::TitrateLot {
                lot,
                sample_kg,
                method,
            } => self.titrate_lot(b, lot, *sample_kg, *method, r, rng)?,
            Operation::ObserveSoap { lot } => self.observe_soap(b, lot, r)?,
            Operation::WashGlassware {
                vessels,
                water,
                water_kg,
            } => self.wash_glassware(b, vessels, water, *water_kg, r)?,
            Operation::CarbonizeInRetort {
                charge,
                coke,
                tar,
                liquor,
                gas,
                settings,
            } => self.carbonize_in_retort(b, charge, [coke, tar, liquor, gas], settings, r)?,
            Operation::DigestInAcid {
                sample,
                acid,
                beaker,
                acid_m3,
                seconds,
            } => self.digest_in_acid(b, sample, acid, beaker, *acid_m3, *seconds, r)?,
            Operation::IgnitePrecipitate {
                paper,
                crucible,
                temperature_k,
                seconds,
            } => self.ignite_precipitate(b, paper, crucible, *temperature_k, *seconds, r)?,
            Operation::CalculateIronFraction {
                balance,
                residue_kg,
                sample_kg,
            } => {
                r.measurements.push(self.calculate_iron_fraction(
                    b,
                    balance,
                    *residue_kg,
                    *sample_kg,
                )?);
            }
            Operation::CalculateLeadFraction {
                balance,
                pbso4_kg,
                sample_kg,
            } => {
                r.measurements
                    .push(self.calculate_lead_fraction(b, balance, *pbso4_kg, *sample_kg)?);
            }
            Operation::CalculateSilverFraction {
                balance,
                bead_kg,
                sample_kg,
            } => {
                r.measurements
                    .push(self.calculate_silver_fraction(b, balance, *bead_kg, *sample_kg)?);
            }
            Operation::CalculateTinFraction {
                balance,
                sno2_kg,
                sample_kg,
            } => {
                r.measurements
                    .push(self.calculate_tin_fraction(b, balance, *sno2_kg, *sample_kg)?);
            }
            Operation::CalculateMercuryFraction {
                balance,
                hg_kg,
                sample_kg,
            } => {
                r.measurements
                    .push(self.calculate_mercury_fraction(b, balance, *hg_kg, *sample_kg)?);
            }
            Operation::CalculateZincFraction {
                balance,
                zno_kg,
                sample_kg,
            } => {
                r.measurements
                    .push(self.calculate_zinc_fraction(b, balance, *zno_kg, *sample_kg)?);
            }
            Operation::GenerateHclGas {
                salt,
                salt_kg,
                acid,
                acid_kg,
                residue,
                off_gas,
                settings,
            } => self.generate_hcl_gas_op(
                b, salt, *salt_kg, acid, *acid_kg, residue, off_gas, settings, r, rng,
            )?,
            Operation::AbsorbHclGas {
                gas,
                absorbent,
                absorbent_kg,
                recovered_acid,
                residual_gas,
                settings,
            } => self.absorb_hcl_gas_op(
                b,
                gas,
                absorbent,
                *absorbent_kg,
                recovered_acid,
                residual_gas,
                settings,
                r,
                rng,
            )?,
            Operation::MixSuperphosphate {
                phosphate,
                phosphate_kg,
                acid,
                acid_kg,
                product,
            } => self.mix_superphosphate_op(
                b,
                phosphate,
                *phosphate_kg,
                acid,
                *acid_kg,
                product,
                r,
                rng,
            )?,
            Operation::CureSuperphosphate { lot, days } => {
                self.cure_superphosphate_op(b, lot, *days, r)?
            }
            Operation::CombineAmmoniaFeeds {
                from,
                into,
                mass_kg,
            } => self.combine_ammonia_feeds_op(b, from, into, *mass_kg, r, rng)?,
            Operation::CrystallizeAmmoniumSulfate {
                liquor,
                liquor_kg,
                acid,
                acid_kg,
                crystals,
                mother_liquor,
                settings,
            } => self.crystallize_ammonium_sulfate_op(
                b,
                liquor,
                *liquor_kg,
                acid,
                *acid_kg,
                crystals,
                mother_liquor,
                settings,
                r,
                rng,
            )?,
            Operation::ExtractPhosphorus {
                sample,
                sample_kg,
                extract,
                mode,
            } => self.extract_phosphorus_op(b, sample, *sample_kg, extract, *mode, r, rng)?,
            Operation::PrecipitatePhosphorus {
                extract,
                precipitate,
                magnesia_mg_mol,
                ammonia_nh3_mol,
            } => self.precipitate_phosphorus_op(
                b,
                extract,
                precipitate,
                *magnesia_mg_mol,
                *ammonia_nh3_mol,
                r,
            )?,
            Operation::IgnitePyrophosphate {
                precipitate,
                ignited,
                temperature_k,
            } => self.ignite_pyrophosphate_op(b, precipitate, ignited, *temperature_k, r, rng)?,
            Operation::CalculatePhosphorusFraction {
                pyrophosphate_kg,
                sample_kg,
                as_p2o5,
            } => {
                r.measurements.push(self.calculate_phosphorus_fraction_op(
                    b,
                    *pyrophosphate_kg,
                    *sample_kg,
                    *as_p2o5,
                )?);
            }
            Operation::TitrateFertilizerAcid { lot, sample_kg } => {
                self.titrate_fertilizer_acid_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::AssayAmmonia { lot, sample_kg } => {
                self.assay_ammonia_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::ObserveFertilizer { lot } => self.observe_fertilizer_op(b, lot, r)?,
            Operation::PrepareElectroSolution {
                solvent,
                solvent_kg,
                salt,
                salt_kg,
                into,
            } => self.prepare_electro_solution_op(
                b,
                solvent,
                *solvent_kg,
                salt,
                *salt_kg,
                into,
                r,
                rng,
            )?,
            Operation::AssembleDaniellCell {
                id,
                zinc_stock,
                zinc_kg,
                copper_stock,
                copper_kg,
                anolyte_stock,
                anolyte_kg,
                catholyte_stock,
                catholyte_kg,
                area_m2,
                gap_m,
                diaphragm_ohm,
                thermal_mode,
            } => self.assemble_daniell_cell_op(
                b,
                id,
                zinc_stock,
                *zinc_kg,
                copper_stock,
                *copper_kg,
                anolyte_stock,
                *anolyte_kg,
                catholyte_stock,
                *catholyte_kg,
                *area_m2,
                *gap_m,
                *diaphragm_ohm,
                *thermal_mode,
                r,
                rng,
            )?,
            Operation::AssembleElectrolysisCell {
                id,
                anode_stock,
                anode_kg,
                cathode_stock,
                cathode_kg,
                bath_stock,
                bath_kg,
                area_m2,
                gap_m,
                stirred,
                thermal_mode,
            } => self.assemble_electrolysis_cell_op(
                b,
                id,
                anode_stock,
                *anode_kg,
                cathode_stock,
                *cathode_kg,
                bath_stock,
                *bath_kg,
                *area_m2,
                *gap_m,
                *stirred,
                *thermal_mode,
                r,
                rng,
            )?,
            Operation::MeasureOpenCircuitVoltage {
                strings,
                wiring_ohm,
            } => self.measure_open_circuit_voltage_op(b, strings, *wiring_ohm, r, rng)?,
            Operation::DischargeDaniellBattery {
                strings,
                wiring_ohm,
                load_mode,
                duration_s,
            } => self.discharge_daniell_battery_op(
                b,
                strings,
                *wiring_ohm,
                *load_mode,
                *duration_s,
                r,
                rng,
            )?,
            Operation::ElectrolyzeWithBattery {
                cell,
                strings,
                wiring_ohm,
                duration_s,
                h2_collector,
                o2_collector,
            } => self.electrolyze_with_battery_op(
                b,
                cell,
                strings,
                *wiring_ohm,
                *duration_s,
                h2_collector.as_deref(),
                o2_collector.as_deref(),
                r,
                rng,
            )?,
            Operation::ElectrolyzeWithPowerSupply {
                cell,
                drive,
                duration_s,
                h2_collector,
                o2_collector,
            } => self.electrolyze_with_power_supply_op(
                b,
                cell,
                *drive,
                *duration_s,
                h2_collector.as_deref(),
                o2_collector.as_deref(),
                r,
                rng,
            )?,
            Operation::WeighElectroElectrode { cell, side } => {
                self.weigh_electro_electrode_op(b, cell, *side, r, rng)?
            }
            Operation::MeasureElectroGasVolume {
                gas_lot,
                wet_over_water,
            } => self.measure_electro_gas_volume_op(b, gas_lot, *wet_over_water, r, rng)?,
            Operation::DisassembleElectroCell {
                cell,
                anode_out,
                cathode_out,
                anolyte_out,
                catholyte_out,
            } => self.disassemble_electro_cell_op(
                b,
                cell,
                anode_out,
                cathode_out,
                anolyte_out,
                catholyte_out.as_deref(),
                r,
            )?,
            Operation::ObserveElectro { target } => self.observe_electro_op(b, target, r)?,
            Operation::PourOrganic { from, to, mass_kg } => {
                self.pour_organic(b, from, to, *mass_kg, r, rng)?
            }
            Operation::DistillCoalTar {
                source,
                charge_kg,
                receivers,
                residue,
                settings,
            } => {
                self.distill_coal_tar(b, source, *charge_kg, receivers, residue, settings, r, rng)?
            }
            Operation::DistillSpirit {
                charge,
                receivers,
                residue,
                settings,
            } => self.distill_spirit(b, charge, receivers, residue, settings, r, rng)?,
            Operation::SampleAtTotalReflux {
                charge,
                sample,
                settings,
            } => self.sample_at_total_reflux(b, charge, sample, settings, r, rng)?,
            Operation::MeasureSpiritStrength { lot } => {
                self.measure_spirit_strength(b, lot, r, rng)?
            }
            Operation::CalculateStillStages {
                pot_fraction,
                distillate_fraction,
            } => self.calculate_still_stages(b, *pot_fraction, *distillate_fraction, r)?,
            Operation::ObserveOrganic { lot } => self.observe_organic(b, lot, r)?,
            Operation::CutCloth { fibre, to, mass_kg } => {
                self.cut_cloth(b, *fibre, to, *mass_kg, r, rng)?
            }
            Operation::OilCloth { .. }
            | Operation::MordantCloth { .. }
            | Operation::DyeCloth { .. }
            | Operation::SoapCloth { .. } => self.wet_operation(b, op, r, rng)?,
            Operation::TestLightFastness {
                cloth,
                piece,
                piece_kg,
                weeks,
            } => self.fastness_test(
                b,
                op,
                cloth,
                piece,
                *piece_kg,
                chemifacta_core::dyeing::fastness::TestKind::Light,
                *weeks,
                r,
                rng,
            )?,
            Operation::TestWashingFastness {
                cloth,
                piece,
                piece_kg,
            } => self.fastness_test(
                b,
                op,
                cloth,
                piece,
                *piece_kg,
                chemifacta_core::dyeing::fastness::TestKind::Washing,
                0,
                r,
                rng,
            )?,
            Operation::TestRubbingFastness {
                cloth,
                piece,
                piece_kg,
            } => self.fastness_test(
                b,
                op,
                cloth,
                piece,
                *piece_kg,
                chemifacta_core::dyeing::fastness::TestKind::Rubbing,
                0,
                r,
                rng,
            )?,
            Operation::ObserveDye { target } => self.observe_dye(b, target, r)?,
            Operation::ReceiveDyePaste {
                alizarin_mol,
                water_mol,
            } => self.receive_dye_paste(b, *alizarin_mol, *water_mol, r, rng)?,
            Operation::PrepareSaltBrine {
                solvent,
                solvent_kg,
                salt,
                salt_kg,
                into,
            } => {
                self.prepare_salt_brine_op(b, solvent, *solvent_kg, salt, *salt_kg, into, r, rng)?
            }
            Operation::AssembleDiaphragmCell {
                cell,
                anode,
                anode_kg,
                cathode,
                cathode_kg,
                catholyte,
                catholyte_kg,
                anolyte,
                anolyte_kg,
                box_salt,
                box_salt_kg,
            } => self.assemble_diaphragm_cell_op(
                b,
                cell,
                (anode, *anode_kg),
                (cathode, *cathode_kg),
                (catholyte, *catholyte_kg),
                (anolyte, *anolyte_kg),
                (*box_salt_kg != 0.0).then_some((box_salt.as_str(), *box_salt_kg)),
                r,
                rng,
            )?,
            Operation::RunDiaphragmCell {
                cell,
                current_a,
                duration_s,
                temperature_k,
                anode_gas,
                cathode_gas,
            } => self.run_diaphragm_cell_op(
                b,
                cell,
                *current_a,
                *duration_s,
                *temperature_k,
                anode_gas,
                cathode_gas.as_deref(),
                r,
                rng,
            )?,
            Operation::AnalyseCellGas { gas_lot } => {
                self.analyse_cell_gas_op(b, gas_lot, r, rng)?
            }
            Operation::TitrateCatholyte { lot, sample_kg } => {
                self.titrate_catholyte_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::AbsorbChlorine {
                lime,
                lime_kg,
                gas,
                temperature_k,
                exposure_s,
                into,
                off_gas,
            } => self.absorb_chlorine_op(
                b,
                lime,
                *lime_kg,
                gas,
                *temperature_k,
                *exposure_s,
                into,
                off_gas,
                r,
                rng,
            )?,
            Operation::AssayAvailableChlorine { lot, sample_kg } => {
                self.assay_available_chlorine_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::PrepareRefiningBath { parts, into } => {
                self.prepare_refining_bath_op(b, parts, into, r, rng)?
            }
            Operation::AssembleRefiningCell {
                cell,
                anode,
                anode_kg,
                cathode,
                cathode_kg,
                bath,
                bath_kg,
                gap_m,
            } => self.assemble_refining_cell_op(
                b,
                cell,
                (anode, *anode_kg),
                (cathode, *cathode_kg),
                (bath, *bath_kg),
                *gap_m,
                r,
                rng,
            )?,
            Operation::RunRefiningCell {
                cell,
                current_a,
                duration_s,
                temperature_k,
            } => {
                self.run_refining_cell_op(b, cell, *current_a, *duration_s, *temperature_k, r, rng)?
            }
            Operation::AssayRefiningBath { lot, sample_kg } => {
                self.assay_refining_bath_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::AssayRefiningSolid { lot, sample_kg } => {
                self.assay_refining_solid_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::MixPhotoSolutions { parts, into } => {
                self.mix_photo_solutions_op(b, parts, into, r, rng)?
            }
            Operation::DissolveSilverInAcid {
                silver,
                silver_kg,
                acid,
                acid_kg,
                into,
            } => {
                self.dissolve_silver_op(b, (silver, *silver_kg), (acid, *acid_kg), into, r, rng)?
            }
            Operation::CoatPhotoSheet {
                sheet,
                substrate,
                salt,
                salt_kg,
                silver,
                silver_kg,
            } => self.coat_photo_sheet_op(
                b,
                sheet,
                *substrate,
                (salt, *salt_kg),
                (silver, *silver_kg),
                r,
                rng,
            )?,
            Operation::ExposePhotoSheet {
                sheet,
                light,
                duration_s,
                wedge,
            } => self.expose_photo_sheet_op(b, sheet, *light, *duration_s, *wedge, r)?,
            Operation::ImmersePhotoSheet {
                sheet,
                bath,
                duration_s,
                temperature_k,
            } => {
                self.immerse_photo_sheet_op(b, sheet, bath, *duration_s, *temperature_k, r, rng)?
            }
            Operation::ReadPhotoDensity { sheet, zone } => {
                self.read_photo_density_op(b, sheet, *zone, r, rng)?
            }
            Operation::WeighPhotoSheet { sheet } => self.weigh_photo_sheet_op(b, sheet, r, rng)?,
            Operation::StripBromine {
                bittern,
                bittern_kg,
                chlorine,
                chlorine_kg,
                water,
                steam_kg,
                iron,
                iron_kg,
                into,
            } => self.strip_bromine_op(
                b,
                (bittern, *bittern_kg),
                (chlorine, *chlorine_kg),
                (water, *steam_kg),
                (iron, *iron_kg),
                into,
                r,
                rng,
            )?,
            Operation::MakePotassiumBromide {
                liquor,
                potash,
                into,
            } => self.make_potassium_bromide_op(b, liquor, potash, into, r, rng)?,
            Operation::AssayBromideSalt { lot, sample_kg } => {
                self.assay_bromide_salt_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::MakeEmulsion {
                gelatin,
                gelatin_kg,
                bromide,
                bromide_kg,
                silver,
                silver_kg,
                water,
                water_kg,
                temperature_k,
                into,
            } => self.make_emulsion_op(
                b,
                (gelatin, *gelatin_kg),
                (bromide, *bromide_kg),
                (silver, *silver_kg),
                (water, *water_kg),
                *temperature_k,
                into,
                r,
                rng,
            )?,
            Operation::RipenEmulsion {
                emulsion,
                temperature_k,
                duration_s,
            } => self.ripen_emulsion_op(b, emulsion, *temperature_k, *duration_s, r, rng)?,
            Operation::WashEmulsion {
                emulsion,
                water,
                water_kg,
                duration_s,
                into,
            } => self.wash_emulsion_op(b, emulsion, (water, *water_kg), *duration_s, into, r)?,
            Operation::CoatDryPlate {
                plate,
                emulsion,
                emulsion_kg,
            } => self.coat_dry_plate_op(b, plate, (emulsion, *emulsion_kg), r, rng)?,
            Operation::Provision(step) => self.provision_op(b, step, r, rng)?,
            Operation::WeighCopperSample { lot } => self.weigh_copper_sample_op(b, lot, r, rng)?,
            Operation::OxidizeCopperPlate {
                plate,
                temperature_k,
                duration_s,
                water_quench,
            } => self.oxidize_copper_plate_op(
                b,
                plate,
                *temperature_k,
                *duration_s,
                *water_quench,
                r,
            )?,
            Operation::PolishCopperPlate { plate, into } => {
                self.polish_copper_plate_op(b, plate, into, r, rng)?
            }
            Operation::ReduceCopperSolution {
                vitriol,
                vitriol_kg,
                rochelle,
                rochelle_kg,
                lye,
                lye_kg,
                sugar,
                sugar_kg,
                temperature_k,
                duration_s,
                into,
            } => self.reduce_copper_solution_op(
                b,
                [
                    (vitriol, *vitriol_kg),
                    (rochelle, *rochelle_kg),
                    (lye, *lye_kg),
                    (sugar, *sugar_kg),
                ],
                *temperature_k,
                *duration_s,
                into,
                r,
                rng,
            )?,
            Operation::FilterCopperPrecipitate {
                slurry,
                water,
                water_kg,
                into,
            } => self.filter_copper_precipitate_op(b, slurry, (water, *water_kg), into, r, rng)?,
            Operation::TestCopperPowder {
                sample,
                sample_kg,
                reagent,
                reagent_kg,
                water,
                water_kg,
                into,
            } => self.test_copper_powder_op(
                b,
                (sample, *sample_kg),
                (reagent, *reagent_kg),
                (water, *water_kg),
                into,
                r,
                rng,
            )?,
            Operation::ReduceCopperInHydrogen {
                sample,
                sample_kg,
                temperature_k,
                into,
            } => self.reduce_copper_in_hydrogen_op(
                b,
                (sample, *sample_kg),
                *temperature_k,
                into,
                r,
                rng,
            )?,
            Operation::RunElectricFurnace {
                quartz,
                quartz_kg,
                carbon,
                carbon_kg,
                power_w,
                duration_s,
                operating_k,
                into,
            } => self.run_electric_furnace_op(
                b,
                (quartz, *quartz_kg),
                (carbon, *carbon_kg),
                *power_w,
                *duration_s,
                *operating_k,
                into,
                r,
                rng,
            )?,
            Operation::AssaySilicon {
                sample,
                sample_kg,
                lye,
                lye_kg,
                duration_s,
                temperature_k,
                into,
            } => self.assay_silicon_op(
                b,
                (sample, *sample_kg),
                (lye, *lye_kg),
                *duration_s,
                *temperature_k,
                into,
                r,
                rng,
            )?,
            Operation::ChlorinateSilicon {
                sample,
                sample_kg,
                reagent,
                reagent_kg,
                reactor_k,
                duration_s,
                trap_k,
                into,
            } => self.chlorinate_silicon_op(
                b,
                (sample, *sample_kg),
                (reagent, *reagent_kg),
                *reactor_k,
                *duration_s,
                *trap_k,
                into,
                r,
                rng,
            )?,
            Operation::RectifyChlorosilane {
                feed,
                stages,
                reflux_ratio,
                heater_w,
                condenser_k,
                equilibrate_s,
                head_limits_k,
                max_duration_s,
                into,
            } => self.rectify_chlorosilane_op(
                b,
                feed,
                &chemifacta_core::silicon::rectify::ColumnSettings {
                    stages: *stages,
                    reflux_ratio: *reflux_ratio,
                    heater_w: *heater_w,
                    condenser_k: *condenser_k,
                    equilibrate_s: *equilibrate_s,
                    head_limits_k: head_limits_k.clone(),
                    max_duration_s: *max_duration_s,
                },
                into,
                r,
                rng,
            )?,
            Operation::AnalyseChlorosilane { lot, sample_kg } => {
                self.analyse_chlorosilane_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::MakeSilverMirror {
                plate,
                liquid,
                reducer,
                duration_s,
                temperature_k,
            } => self.make_silver_mirror_op(
                b,
                plate,
                liquid,
                *reducer,
                *duration_s,
                *temperature_k,
                r,
                rng,
            )?,
            Operation::ReadMirror { plate } => self.read_mirror_op(b, plate, r, rng)?,
            Operation::RecoverSilverWithIron {
                bath,
                iron,
                iron_kg,
                duration_s,
                temperature_k,
            } => self.recover_silver_op(
                b,
                bath,
                (iron, *iron_kg),
                *duration_s,
                *temperature_k,
                r,
                rng,
            )?,
            Operation::PrepareAccumulatorAcid { parts, into } => {
                self.prepare_accumulator_acid_op(b, parts, into, r, rng)?
            }
            Operation::PastePlate {
                grid,
                grid_kg,
                litharge,
                litharge_kg,
                into,
            } => {
                self.paste_plate_op(b, (grid, *grid_kg), (litharge, *litharge_kg), into, r, rng)?
            }
            Operation::AssembleAccumulator {
                cell,
                negative,
                negative_kg,
                positive,
                positive_kg,
                acid,
                acid_kg,
                gap_m,
            } => self.assemble_accumulator_op(
                b,
                cell,
                (negative, *negative_kg),
                (positive, *positive_kg),
                (acid, *acid_kg),
                *gap_m,
                r,
                rng,
            )?,
            Operation::RunAccumulator {
                cell,
                direction,
                current_a,
                duration_s,
                temperature_k,
                cutoff_v,
            } => self.run_accumulator_op(
                b,
                cell,
                *direction,
                *current_a,
                *duration_s,
                *temperature_k,
                *cutoff_v,
                r,
                rng,
            )?,
            Operation::ReadAccumulatorHydrometer { target } => {
                self.read_accumulator_hydrometer_op(b, target, r, rng)?
            }
            Operation::AssayAccumulatorAcid { lot, sample_kg } => {
                self.assay_accumulator_acid_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::PrepareDryCellElectrolyte { parts, into } => {
                self.prepare_dry_cell_electrolyte_op(b, parts, into, r, rng)?
            }
            Operation::AssembleDryCell {
                id,
                zinc,
                ore,
                carbon,
                electrolyte,
            } => self.assemble_dry_cell_op(
                b,
                id,
                (&zinc.0, zinc.1),
                (&ore.0, ore.1),
                (&carbon.0, carbon.1),
                (&electrolyte.0, electrolyte.1),
                r,
                rng,
            )?,
            Operation::RunDryCell {
                cell,
                load_ohm,
                duration_s,
                temperature_k,
                cutoff_v,
            } => self.run_dry_cell_op(
                b,
                cell,
                *load_ohm,
                *duration_s,
                *temperature_k,
                *cutoff_v,
                r,
                rng,
            )?,
            Operation::AssayManganeseOre { lot, sample_kg } => {
                self.assay_manganese_ore_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::RoastNickelOre {
                lot,
                mass_kg,
                temperature_k,
                air_ratio,
                hold_s,
                into,
            } => self.roast_nickel_op(
                b,
                false,
                lot,
                *mass_kg,
                chemifacta_core::metallurgy::nickel::RoastSettings {
                    temperature_k: *temperature_k,
                    air_ratio: *air_ratio,
                    hold_s: *hold_s,
                },
                into,
                r,
                rng,
            )?,
            Operation::DeadRoastNickelMatte {
                lot,
                mass_kg,
                temperature_k,
                air_ratio,
                hold_s,
                into,
            } => self.roast_nickel_op(
                b,
                true,
                lot,
                *mass_kg,
                chemifacta_core::metallurgy::nickel::RoastSettings {
                    temperature_k: *temperature_k,
                    air_ratio: *air_ratio,
                    hold_s: *hold_s,
                },
                into,
                r,
                rng,
            )?,
            Operation::SmeltNickelMatte {
                calcine,
                fluxes,
                hold_s,
                matte_out,
                slag_out,
            } => self.smelt_nickel_op(b, calcine, fluxes, *hold_s, matte_out, slag_out, r, rng)?,
            Operation::RefineNickelMatte {
                matte,
                fluxes,
                into,
                slag_out,
            } => self.refine_nickel_op(b, matte, fluxes, into, slag_out, r, rng)?,
            Operation::ReduceNickelOxide {
                oxide,
                charcoal,
                temperature_k,
                hold_s,
                into,
            } => {
                self.reduce_nickel_op(b, oxide, charcoal, *temperature_k, *hold_s, into, r, rng)?
            }
            Operation::DissolveNickelOxide {
                oxide,
                acid,
                into,
                residue_out,
            } => self.dissolve_nickel_op(b, oxide, acid, into, residue_out, r, rng)?,
            Operation::PrecipitateNickelHydroxide {
                liquor,
                soda,
                into,
                filtrate_out,
            } => self.precipitate_nickel_op(b, liquor, soda, into, filtrate_out, r, rng)?,
            Operation::AssembleNickelIronCell {
                id,
                hydroxide,
                conductor,
                iron,
                electrolyte,
            } => self.assemble_nickel_iron_op(
                b,
                id,
                [hydroxide, conductor, iron, electrolyte],
                r,
                rng,
            )?,
            Operation::RunNickelIronCell {
                cell,
                direction,
                current_a,
                duration_s,
                temperature_k,
                limit_v,
            } => self.run_nickel_iron_op(
                b,
                cell,
                *direction,
                *current_a,
                *duration_s,
                *temperature_k,
                *limit_v,
                r,
                rng,
            )?,
            Operation::AssayNickelSample { lot, sample_kg } => {
                self.assay_nickel_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::InstallNuclearDetector { instrument } => {
                self.install_nuclear_detector_op(b, instrument)?
            }
            Operation::ReceiveNuclearSample {
                into,
                stock,
                mol,
                age_years,
            } => self.receive_nuclear_sample_op(b, into, *stock, *mol, *age_years)?,
            Operation::SeparateNuclearSample {
                sample,
                precipitate,
                liquid,
                fractions,
            } => self.separate_nuclear_sample_op(b, sample, precipitate, liquid, fractions)?,
            Operation::WaitNuclear { seconds } => self.wait_nuclear_op(b, *seconds)?,
            Operation::MeasureNuclearBackground {
                instrument,
                setup,
                seconds,
            } => self.measure_nuclear_op(b, instrument, None, setup, *seconds, r)?,
            Operation::MeasureNuclearSample {
                instrument,
                sample,
                setup,
                seconds,
            } => self.measure_nuclear_op(b, instrument, Some(sample), setup, *seconds, r)?,
            Operation::CalculateNuclearNet {
                instrument,
                gross,
                gross_sigma,
                background,
                background_sigma,
            } => r.measurements.push(self.calculate_nuclear_net(
                b,
                instrument,
                (*gross, *gross_sigma),
                (*background, *background_sigma),
            )?),
            Operation::FitNuclearHalfLife {
                instrument,
                points,
                with_floor,
            } => r.measurements.push(self.fit_nuclear_half_life(
                b,
                instrument,
                points,
                *with_floor,
            )?),
            Operation::ReceiveNuclearLot { into, lot } => {
                self.receive_nuclear_lot_op(b, into, lot)?
            }
            Operation::RunOreStep {
                step,
                from,
                liquid,
                solid,
                gas,
            } => self.run_ore_step_op(b, step, from, liquid, solid, gas)?,
            Operation::PrepareSmelterBath { parts, into } => {
                self.prepare_smelter_bath_op(b, parts, into, r, rng)?
            }
            Operation::AssembleSmelter {
                cell,
                bath,
                bath_kg,
                anode,
                anode_kg,
                gap_m,
            } => self.assemble_smelter_op(
                b,
                cell,
                (bath, *bath_kg),
                (anode, *anode_kg),
                *gap_m,
                r,
                rng,
            )?,
            Operation::HeatSmelter { cell, target_k } => {
                self.heat_smelter_op(b, cell, *target_k, r, rng)?
            }
            Operation::RunSmelter {
                cell,
                current_a,
                duration_s,
                furnace_w,
            } => self.run_smelter_op(b, cell, *current_a, *duration_s, *furnace_w, r, rng)?,
            Operation::FeedSmelter { cell, lot, lot_kg } => {
                self.feed_smelter_op(b, cell, (lot, *lot_kg), r, rng)?
            }
            Operation::TapSmelterMetal { cell, into } => {
                self.tap_smelter_metal_op(b, cell, into, r, rng)?
            }
            Operation::SampleSmelterBath {
                cell,
                sample_kg,
                into,
            } => self.sample_smelter_bath_op(b, cell, *sample_kg, into, r, rng)?,
            Operation::AssaySmelterBath { lot, sample_kg } => {
                self.assay_smelter_bath_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::PrepareBayerLiquor {
                caustic,
                caustic_kg,
                water,
                water_kg,
                into,
            } => self.prepare_bayer_liquor_op(
                b,
                [(caustic, *caustic_kg), (water, *water_kg)],
                into,
                r,
                rng,
            )?,
            Operation::DigestBauxite {
                ore,
                ore_kg,
                liquor,
                liquor_kg,
                temperature_k,
                duration_s,
                liquor_into,
                residue_into,
            } => self.digest_bauxite_op(
                b,
                (ore, *ore_kg),
                (liquor, *liquor_kg),
                *temperature_k,
                *duration_s,
                liquor_into,
                residue_into,
                r,
                rng,
            )?,
            Operation::WashRedMud {
                liquor,
                residue,
                stages,
                liquor_into,
                mud_into,
            } => {
                self.wash_red_mud_op(b, liquor, residue, *stages, liquor_into, mud_into, r, rng)?
            }
            Operation::PrecipitateHydrate {
                liquor,
                liquor_kg,
                seed,
                temperature_k,
                duration_s,
                liquor_into,
                hydrate_into,
            } => self.precipitate_hydrate_op(
                b,
                (liquor, *liquor_kg),
                seed.as_ref().map(|(id, kg)| (id.as_str(), *kg)),
                *temperature_k,
                *duration_s,
                liquor_into,
                hydrate_into,
                r,
                rng,
            )?,
            Operation::CalcineHydrate {
                lot,
                lot_kg,
                temperature_k,
                duration_s,
                into,
            } => self.calcine_hydrate_op(
                b,
                (lot, *lot_kg),
                *temperature_k,
                *duration_s,
                into,
                r,
                rng,
            )?,
            Operation::AssayBayerSolid { lot, sample_kg } => {
                self.assay_bayer_solid_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::AssayBayerLiquor { lot, sample_kg } => {
                self.assay_bayer_liquor_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::CalcineCoke {
                lot,
                lot_kg,
                temperature_k,
                duration_s,
                into,
            } => {
                self.calcine_coke_op(b, (lot, *lot_kg), *temperature_k, *duration_s, into, r, rng)?
            }
            Operation::MixAnodePaste {
                filler,
                filler_kg,
                pitch,
                pitch_kg,
                into,
            } => {
                self.mix_anode_paste_op(b, (filler, *filler_kg), (pitch, *pitch_kg), into, r, rng)?
            }
            Operation::BakeAnode {
                lot,
                temperature_k,
                duration_s,
                into,
            } => self.bake_anode_op(b, lot, *temperature_k, *duration_s, into, r, rng)?,
            Operation::AssayAnodeCarbon { lot, sample_kg } => {
                self.assay_anode_carbon_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::MakeHydrofluoricAcid {
                spar,
                spar_kg,
                acid,
                acid_kg,
                water,
                water_kg,
                temperature_k,
                duration_s,
                acid_into,
                residue_into,
            } => self.make_hydrofluoric_acid_op(
                b,
                (spar, *spar_kg),
                (acid, *acid_kg),
                (water, *water_kg),
                *temperature_k,
                *duration_s,
                acid_into,
                residue_into,
                r,
                rng,
            )?,
            Operation::PrecipitateCryolite {
                acid,
                acid_kg,
                alumina,
                alumina_kg,
                soda,
                soda_kg,
                cryolite_into,
                liquor_into,
            } => self.precipitate_cryolite_op(
                b,
                (acid, *acid_kg),
                (alumina, *alumina_kg),
                (soda, *soda_kg),
                cryolite_into,
                liquor_into,
                r,
                rng,
            )?,
            Operation::FluorinateAlumina {
                spar,
                spar_kg,
                acid,
                acid_kg,
                alumina,
                alumina_kg,
                temperature_k,
                duration_s,
                solid_into,
                residue_into,
            } => self.fluorinate_alumina_op(
                b,
                (spar, *spar_kg),
                (acid, *acid_kg),
                (alumina, *alumina_kg),
                *temperature_k,
                *duration_s,
                solid_into,
                residue_into,
                r,
                rng,
            )?,
            Operation::AssayFluorideSolid { lot, sample_kg } => {
                self.assay_fluoride_solid_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::AssayHydrofluoricAcid { lot, sample_kg } => {
                self.assay_hydrofluoric_acid_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::CalculateElectrodeMassChange {
                balance,
                side,
                before_kg,
                after_kg,
            } => r.measurements.push(
                self.calculate_electrode_mass_change(b, balance, *side, *before_kg, *after_kg)?,
            ),
            Operation::CalculateCurrentEfficiency {
                balance,
                gain_kg,
                charge_c,
            } => r
                .measurements
                .push(self.calculate_current_efficiency(b, balance, *gain_kg, *charge_c)?),
            Operation::ChargeWetCopperTank {
                tank,
                solids,
                liquids,
            } => self.charge_wet_copper_tank_op(b, tank, solids, liquids, r, rng)?,
            Operation::AddToWetCopperTank { tank, stock, kg } => {
                self.add_to_wet_copper_tank_op(b, tank, stock, *kg, r, rng)?
            }
            Operation::RunWetCopperTank {
                tank,
                duration_s,
                temperature_k,
                aerated,
            } => {
                self.run_wet_copper_tank_op(b, tank, *duration_s, *temperature_k, *aerated, r, rng)?
            }
            Operation::SeparateWetCopperTank {
                tank,
                liquor_into,
                solids_into,
                iron_into,
            } => self.separate_wet_copper_tank_op(
                b,
                tank,
                liquor_into,
                solids_into,
                iron_into.as_deref(),
                r,
                rng,
            )?,
            Operation::AssayWetCopperLiquor { lot, sample_kg } => {
                self.assay_wet_copper_liquor_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::AssayWetCopperSolid { lot, sample_kg } => {
                self.assay_wet_copper_solid_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::ChargeCopperHearth {
                hearth,
                stocks,
                temperature_k,
            } => self.charge_copper_hearth_op(b, hearth, stocks, *temperature_k, r, rng)?,
            Operation::AddToCopperHearth { hearth, stock, kg } => {
                self.add_to_copper_hearth_op(b, hearth, stock, *kg, r, rng)?
            }
            Operation::BlowCopperHearth {
                hearth,
                duration_s,
                air,
            } => self.blow_copper_hearth_op(b, hearth, *duration_s, *air, r, rng)?,
            Operation::PoleCopperHearth { hearth, stock, kg } => {
                self.pole_copper_hearth_op(b, hearth, stock, *kg, r, rng)?
            }
            Operation::SkimCopperHearth { hearth, slag_into } => {
                self.skim_copper_hearth_op(b, hearth, slag_into, r, rng)?
            }
            Operation::SampleCopperHearth { hearth, into, kg } => {
                self.sample_copper_hearth_op(b, hearth, into, *kg, r, rng)?
            }
            Operation::CastCopperAnode { hearth, anode_into } => {
                self.cast_copper_anode_op(b, hearth, anode_into, r, rng)?
            }
            Operation::AssayCopperSample { lot, sample_kg } => {
                self.assay_copper_sample_op(b, lot, *sample_kg, r, rng)?
            }
            Operation::HpWashGas { .. }
            | Operation::HpDeoxidizeGas { .. }
            | Operation::HpBurnHydrogen { .. }
            | Operation::HpMixGases { .. }
            | Operation::HpDryGas { .. }
            | Operation::HpCompressGas { .. }
            | Operation::HpRunSynthesisTube { .. }
            | Operation::HpTitrateAmmonia { .. }
            | Operation::HpMeasureGasWater { .. }
            | Operation::HpAnalyseGas { .. }
            | Operation::HpWeighLot { .. }
            | Operation::HpObserve { .. } => self.apply_high_pressure(b, op, r, rng)?,
            Operation::CoalRunGenerator { .. }
            | Operation::CoalShiftGas { .. }
            | Operation::CoalScrubGas { .. }
            | Operation::CoalCopperWash { .. }
            | Operation::CoalRegenerateLiquor { .. }
            | Operation::CoalAnalyseGas { .. }
            | Operation::CoalMeasureCarbonMonoxide { .. } => self.apply_coal_gas(b, op, r, rng)?,
            Operation::AirLiquefy { .. }
            | Operation::AirBoilOff { .. }
            | Operation::AirRunPlant { .. } => self.apply_air_separation(b, op, r, rng)?,
            Operation::CokeWaterWash { .. }
            | Operation::CokeAmmoniaWash { .. }
            | Operation::CokeSeparate { .. } => self.apply_coke_oven(b, op, r, rng)?,
            Operation::NitricRetort { .. }
            | Operation::NitricOxidizeAmmonia { .. }
            | Operation::NitricAbsorbGas { .. }
            | Operation::NitricSodaBottle { .. }
            | Operation::NitricTitrate { .. }
            | Operation::NitricHydrometer { .. }
            | Operation::NitricVentGas { .. }
            | Operation::NitricWeighLot { .. }
            | Operation::NitricObserve { .. }
            | Operation::NitricPour { .. } => self.apply_nitric(b, op, r, rng)?,
            Operation::ReceivePetroleum { .. }
            | Operation::PourPetroleum { .. }
            | Operation::WeighPetroleum { .. }
            | Operation::RetortShale { .. }
            | Operation::DistillPetroleum { .. }
            | Operation::WashOilAcid { .. }
            | Operation::WashOilSoda { .. }
            | Operation::PressParaffin { .. }
            | Operation::FireTestOil { .. }
            | Operation::MeasureOilGravity { .. }
            | Operation::ObservePetroleum { .. } => self.apply_petroleum(b, op, r, rng)?,
            Operation::PourRubber { .. }
            | Operation::WeighRubber { .. }
            | Operation::CoagulateLatex { .. }
            | Operation::MillSulphur { .. }
            | Operation::CureRubber { .. }
            | Operation::AssayCombinedSulphur { .. }
            | Operation::SwellRubber { .. }
            | Operation::StretchRubber { .. }
            | Operation::ObserveRubber { .. } => self.apply_rubber(b, op, r, rng)?,
            Operation::PourResin { .. }
            | Operation::WeighResin { .. }
            | Operation::DistillWoodResin { .. }
            | Operation::OxidizeMethanolResin { .. }
            | Operation::MakeHexaResin { .. }
            | Operation::ExtractTarPhenolResin { .. }
            | Operation::AcidifyPhenoxideResin { .. }
            | Operation::SynthesizePhenolResin { .. }
            | Operation::CondensePhenolicResin { .. }
            | Operation::CompoundPhenolicResin { .. }
            | Operation::CurePhenolicResin { .. }
            | Operation::CoagulateMilkResin { .. }
            | Operation::HardenCaseinResin { .. }
            | Operation::TestResinSolvent { .. }
            | Operation::TestResinHeat { .. }
            | Operation::MeasureResinPiece { .. }
            | Operation::ObserveResin { .. } => self.apply_resin(b, op, r, rng)?,
            Operation::PourCellulose { .. }
            | Operation::WeighCellulose { .. }
            | Operation::MakeCs2Cellulose { .. }
            | Operation::CookPulpCellulose { .. }
            | Operation::PurifyPulpCellulose { .. }
            | Operation::SteepAgeCellulose { .. }
            | Operation::XanthateCellulose { .. }
            | Operation::DissolveRipenCellulose { .. }
            | Operation::SpinViscoseRayonCellulose { .. }
            | Operation::CastCellophaneCellulose { .. }
            | Operation::PrepareCuprammoniumCellulose { .. }
            | Operation::SpinCuprammoniumCellulose { .. }
            | Operation::MeasureCellulose { .. }
            | Operation::TestCelluloseIdentification { .. }
            | Operation::ObserveCellulose { .. } => self.apply_cellulose(b, op, r, rng)?,
            Operation::PourFerm { .. }
            | Operation::WeighFerm { .. }
            | Operation::PressJuiceFerm { .. }
            | Operation::MashMaltFerm { .. }
            | Operation::CookAcidFerm { .. }
            | Operation::FermentAlcoholFerm { .. }
            | Operation::FermentAceticFerm { .. }
            | Operation::StripBeerFerm { .. }
            | Operation::TestFerm { .. }
            | Operation::ObserveFerm { .. } => self.apply_ferm(b, op, r, rng)?,
            Operation::PourPharma { .. }
            | Operation::WeighPharma { .. }
            | Operation::CarboxylatePharma { .. }
            | Operation::AcidifyPharma { .. }
            | Operation::RecrystallisePharma { .. }
            | Operation::DryPharma { .. }
            | Operation::AcetylateAnilinePharma { .. }
            | Operation::AcetylateSalicylicPharma { .. }
            | Operation::DrownPharma { .. }
            | Operation::EsterifyPharma { .. }
            | Operation::EtherPharma { .. }
            | Operation::ChloroformPharma { .. }
            | Operation::RectifyPharma { .. }
            | Operation::TestPharma { .. }
            | Operation::ObservePharma { .. } => self.apply_pharma(b, op, r, rng)?,
            Operation::PourFood { .. }
            | Operation::WeighFood { .. }
            | Operation::MeltFood { .. }
            | Operation::DefecateFood { .. }
            | Operation::CarbonateFood { .. }
            | Operation::EvaporateFood { .. }
            | Operation::FilterCharFood { .. }
            | Operation::SweetenOffFood { .. }
            | Operation::RevivifyFood { .. }
            | Operation::CrystalliseFood { .. }
            | Operation::DryFood { .. }
            | Operation::TestFood { .. }
            | Operation::ObserveFood { .. } => self.apply_food(b, op, r, rng)?,
            Operation::ConfigureEquilibrium { vessel, settings } => {
                if !self.brine_mode {
                    return Err(LabError::Invalid(
                        "use Lab::new_brine for M3c equilibrium settings".into(),
                    ));
                }
                settings.validate(&self.chemistry)?;
                let mut v = self.vessel(b, vessel)?.clone();
                v.equilibrium_ph = None;
                b.vessels.insert(vessel.clone(), v);
            }
            Operation::Transfer {
                from,
                to,
                fraction: f,
                selection,
            } => {
                self.transfer(b, from, to, *f, *selection, r)?;
                self.equilibrium(b, from, r)?;
                self.equilibrium(b, to, r)?;
            }
            Operation::WeighAdd {
                from,
                to,
                mass_kg,
                selection,
            } => {
                nonnegative(*mass_kg, "dose mass")?;
                let source = self.vessel(b, from)?;
                let selected: Vec<_> = source
                    .inventory
                    .iter()
                    .filter(|a| selected(a.phase, *selection))
                    .cloned()
                    .collect();
                let available = self.chemistry.mass(&selected)?;
                if available <= 0.0 || *mass_kg > available {
                    return Err(LabError::Invalid(
                        "requested mass exceeds selected stock".into(),
                    ));
                }
                r.warnings.push(Warning::IdealDispensing);
                self.transfer(b, from, to, mass_kg / available, *selection, r)?;
                self.equilibrium(b, from, r)?;
                self.equilibrium(b, to, r)?;
            }
            Operation::Mix { vessel } => {
                let mut v = self.vessel(b, vessel)?.clone();
                v.mixed = true;
                b.vessels.insert(vessel.clone(), v);
                self.equilibrium(b, vessel, r)?;
            }
            Operation::SetBath {
                vessel,
                temperature_k,
            } => {
                let mut v = self.vessel(b, vessel)?.clone();
                if let Some(t) = temperature_k {
                    self.temperature_range(vessel, *t, v.spec.maximum_temperature_k)?;
                    r.heat.bath_j += (self.chemistry.cp(&v.inventory)?
                        + v.spec.heat_capacity_j_per_k)
                        * (t - v.temperature_k);
                    v.temperature_k = *t;
                }
                v.bath_k = *temperature_k;
                v.equilibrium_ph = None;
                b.vessels.insert(vessel.clone(), v);
                self.equilibrium(b, vessel, r)?;
            }
            Operation::SetHeater {
                heater,
                vessel,
                power_w,
                evaporation_fraction,
            } => {
                self.vessel(b, vessel)?;
                let h = b
                    .heaters
                    .get_mut(heater)
                    .ok_or_else(|| LabError::MissingEquipment(heater.clone()))?;
                nonnegative(*power_w, "heater power")?;
                fraction(*evaporation_fraction)?;
                if *power_w > h.maximum_power_w {
                    return Err(LabError::Invalid("heater exceeds rated power".into()));
                }
                h.vessel = Some(vessel.clone());
                h.power_w = *power_w;
                h.evaporation_fraction = *evaporation_fraction;
            }
            Operation::Advance { seconds } => {
                nonnegative(*seconds, "advance seconds")?;
                // Bounded work, 1-s maximum fixed step plus a final remainder.
                if *seconds > 86400.0 {
                    return Err(LabError::Invalid(
                        "advance is limited to 86400 s per operation".into(),
                    ));
                }
                let mut remaining = *seconds;
                // RT1b-3: a vessel whose full 1-s step returned its state bit
                // for bit and booked no heat is a fixed point: each later 1-s
                // step of this operation would compute exactly the same, so
                // it only appends the same warnings (results are unchanged
                // to the bit; nothing is approximated).
                let mut idle: std::collections::BTreeMap<String, Vec<Warning>> =
                    std::collections::BTreeMap::new();
                while remaining > 0.0 {
                    let dt = remaining.min(1.0);
                    self.tick(b, dt, r, (dt == 1.0).then_some(&mut idle))?;
                    b.elapsed_s += dt;
                    finite(b.elapsed_s, "clock")?;
                    remaining -= dt;
                }
            }
            Operation::Evaporate { vessel, water_kg } => {
                nonnegative(*water_kg, "evaporated water mass")?;
                self.evaporate(b, vessel, water_kg / WATER_MOLAR_KG, true, r)?;
                self.equilibrium(b, vessel, r)?;
            }
            Operation::EvaporateFor {
                vessel,
                seconds,
                power_w,
            } => {
                self.evaporate_for(b, vessel, *seconds, *power_w, r)?;
            }
            Operation::Dry { vessel } => {
                let n = self
                    .chemistry
                    .water_mol(&self.vessel(b, vessel)?.inventory)?;
                self.evaporate(b, vessel, n, true, r)?;
                self.equilibrium(b, vessel, r)?;
            }
            Operation::Filter {
                from,
                filtrate,
                paper,
            } => {
                if from == filtrate || from == paper || filtrate == paper {
                    return Err(LabError::Invalid(
                        "filter requires three distinct containers".into(),
                    ));
                }
                self.vessel(b, from)?;
                self.vessel(b, filtrate)?;
                if self.vessel(b, paper)?.spec.kind != VesselKind::FilterPaper {
                    return Err(LabError::Invalid(
                        "residue destination must be filter paper".into(),
                    ));
                }
                r.warnings.push(Warning::IdealFilterNoEntrainedLiquid);
                if self
                    .vessel(b, from)?
                    .inventory
                    .iter()
                    .any(|a| selected(a.phase, Selection::Solid))
                {
                    self.transfer(b, from, paper, 1.0, Selection::Solid, r)?;
                }
                if self
                    .vessel(b, from)?
                    .inventory
                    .iter()
                    .any(|a| selected(a.phase, Selection::Liquid))
                {
                    self.transfer(b, from, filtrate, 1.0, Selection::Liquid, r)?;
                }
                self.equilibrium(b, filtrate, r)?;
            }
            Operation::FilterWet {
                from,
                filtrate,
                paper,
                retained_liquid_fraction,
            } => {
                self.filter_wet(b, from, filtrate, paper, *retained_liquid_fraction, r)?;
            }
            Operation::WashCrystals {
                paper,
                wash,
                waste,
                wash_water_kg,
                displacement_fraction,
            } => {
                self.wash_crystals(
                    b,
                    paper,
                    wash,
                    waste,
                    *wash_water_kg,
                    *displacement_fraction,
                    r,
                )?;
            }
            Operation::FlameTest { vessel } => self.flame_test(b, vessel, r)?,
            Operation::Measure {
                vessel,
                instrument,
                tare_kg,
            } => {
                let v = self.vessel(b, vessel)?;
                let i = b
                    .instruments
                    .get(instrument)
                    .ok_or_else(|| LabError::MissingEquipment(instrument.clone()))?;
                finite(*tare_kg, "tare")?;
                if i.kind != InstrumentKind::Balance && *tare_kg != 0.0 {
                    return Err(LabError::Invalid("tare only applies to a balance".into()));
                }
                let (truth, unit) = match i.kind {
                    InstrumentKind::AmmoniaConcentration => {
                        return Err(LabError::Invalid(
                            "use the test tower concentration assay".into(),
                        ));
                    }
                    InstrumentKind::Voltmeter | InstrumentKind::Ammeter => {
                        return Err(LabError::Invalid(
                            "use the electrochemistry bench to read a voltmeter or ammeter".into(),
                        ));
                    }
                    InstrumentKind::Hydrometer => {
                        return Err(LabError::Invalid(
                            "use the organic bench to take a spirit's strength".into(),
                        ));
                    }
                    InstrumentKind::ProcessMeter => {
                        return Err(LabError::Invalid(
                            "read the meters of the furnace, the flask and the column on the silicon bench"
                                .into(),
                        ));
                    }
                    InstrumentKind::Photometer => {
                        return Err(LabError::Invalid(
                            "read the densitometer and the reflectometer on the photographic bench"
                                .into(),
                        ));
                    }
                    InstrumentKind::ElectricityMeter | InstrumentKind::SteamMeter => {
                        return Err(LabError::Invalid(
                            "the power and steam meters run on the high-pressure bench".into(),
                        ));
                    }
                    InstrumentKind::Balance => (
                        self.chemistry.mass(&v.inventory)? + v.spec.tare_kg - tare_kg,
                        Unit::Kilogram,
                    ),
                    InstrumentKind::Thermometer => (v.temperature_k, Unit::Kelvin),
                    InstrumentKind::Volume => {
                        (self.chemistry.volume(&v.inventory)?, Unit::CubicMetre)
                    }
                    InstrumentKind::PhMeter => match v.equilibrium_ph {
                        Some(ph) => (ph, Unit::Ph),
                        None => {
                            r.warnings.push(Warning::PhUnavailable {
                                vessel: vessel.clone(),
                            });
                            return Ok(());
                        }
                    },
                };
                if i.calibration == Calibration::Uncalibrated {
                    r.warnings.push(Warning::UncalibratedInstrument);
                }
                r.measurements.push(instruments::measure(
                    truth,
                    unit,
                    vessel,
                    instrument,
                    b.elapsed_s,
                    i,
                    rng,
                )?);
            }
            Operation::Calibrate {
                instrument,
                systematic_bias,
            } => {
                finite(*systematic_bias, "calibration residual bias")?;
                let i = b
                    .instruments
                    .get_mut(instrument)
                    .ok_or_else(|| LabError::MissingEquipment(instrument.clone()))?;
                i.systematic_bias = *systematic_bias;
                i.calibration = Calibration::Calibrated;
            }
            Operation::Indicate { vessel, indicator } => {
                let v = self.vessel(b, vessel)?;
                r.warnings.push(Warning::IndicatorIsNonPerturbingProbe);
                if let Some(ph) = v.equilibrium_ph {
                    if let Some(reading) = instruments::indicate(ph, vessel, *indicator) {
                        r.indicator = Some(reading);
                    } else {
                        r.warnings.push(Warning::IndicatorOutsideColorModel);
                    }
                } else {
                    r.warnings.push(Warning::PhUnavailable {
                        vessel: vessel.clone(),
                    });
                }
            }
            Operation::Observe { vessel } => {
                let v = self.vessel(b, vessel)?;
                let solids = self.solid_info(&v.inventory)?;
                let kind = if solids.0 > 1e-8 {
                    if self.chemistry.water_mol(&v.inventory)? > 0.0 && v.mixed {
                        ObservationKind::Turbid { color: solids.1 }
                    } else {
                        ObservationKind::SolidPresent { color: solids.1 }
                    }
                } else {
                    ObservationKind::NoVisibleChange
                };
                r.observations.push(Observation {
                    vessel: vessel.clone(),
                    kind,
                });
            }
        }
        Ok(())
    }

    fn transfer(
        &self,
        b: &mut Bench,
        from: &str,
        to: &str,
        f: f64,
        selection: Selection,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        fraction(f)?;
        if from == to {
            return Err(LabError::Invalid(
                "source and destination must differ".into(),
            ));
        }
        let mut source = self.vessel(b, from)?.clone();
        let mut dest = self.vessel(b, to)?.clone();
        if selection == Selection::Suspension && !source.mixed {
            return Err(LabError::Invalid(
                "mix before transferring a homogeneous suspension".into(),
            ));
        }
        let mut moved = Vec::new();
        for a in &mut source.inventory {
            if selected(a.phase, selection) {
                let n = a.mol * f;
                moved.push(ChemicalAmount {
                    mol: n,
                    ..a.clone()
                });
                a.mol -= n;
            }
        }
        if moved.iter().all(|a| a.mol == 0.0) {
            return Err(LabError::Invalid("no material in selected phase".into()));
        }
        let old_cp = self.chemistry.cp(&dest.inventory)? + dest.spec.heat_capacity_j_per_k;
        let sensible = old_cp * (dest.temperature_k - REFERENCE_K)
            + self.chemistry.cp(&moved)? * (source.temperature_k - REFERENCE_K);
        dest.inventory.extend(moved);
        dest.inventory = self.chemistry.normalize(&dest.inventory)?;
        let new_cp = self.chemistry.cp(&dest.inventory)? + dest.spec.heat_capacity_j_per_k;
        let mixed_t = REFERENCE_K + sensible / new_cp;
        if let Some(t) = dest.bath_k {
            r.heat.bath_j += new_cp * (t - mixed_t);
        }
        dest.temperature_k = dest.bath_k.unwrap_or(mixed_t);
        dest.equilibrium_ph = None;
        dest.mixed = selection == Selection::Suspension;
        source.inventory = self.chemistry.normalize(&source.inventory)?;
        source.equilibrium_ph = None;
        b.vessels.insert(from.into(), source);
        b.vessels.insert(to.into(), dest);
        Ok(())
    }

    fn equilibrium(&self, b: &mut Bench, id: &str, r: &mut StepResult) -> Result<(), LabError> {
        if self.metallurgy_mode {
            return self.iron_equilibrium(b, id, r);
        }
        if self.sulfuric_mode {
            return self.sulfuric_equilibrium(b, id, r, true).map(|_| ());
        }
        if self.brine_mode && !self.needs_m2(b, id)? {
            return self.brine_equilibrium(b, id, r);
        }
        let mut v = self.vessel(b, id)?.clone();
        v.equilibrium_ph = None;
        if self.chemistry.water_mol(&v.inventory)? == 0.0 {
            if v.inventory.iter().any(|a| a.phase == Phase::Aqueous) {
                r.warnings.push(Warning::DryResidueSpeciationUnavailable);
            }
            b.vessels.insert(id.into(), v);
            return Ok(());
        }
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        if v.temperature_k != REFERENCE_K {
            r.warnings.push(Warning::EquilibriumOutsideRange {
                vessel: id.into(),
                temperature_k: v.temperature_k,
            });
            b.vessels.insert(id.into(), v);
            return Ok(());
        }
        let input = AqueousInput {
            inventory: self.chemistry.mixture(&if self.brine_mode {
                self.m2_inventory(&v.inventory)?
            } else {
                v.inventory.clone()
            })?,
            volume: Volume(self.chemistry.volume(&v.inventory)?),
            temperature: Temperature(v.temperature_k),
            pressure: Pressure(100000.0),
        };
        let result = match equilibrate(
            &input,
            &self.chemistry.equilibrium,
            &self.chemistry.elements,
            &SolverOptions {
                activity_model: if self.brine_mode {
                    chemifacta_core::aqueous::ActivityModel::Davies
                } else {
                    chemifacta_core::aqueous::ActivityModel::Ideal
                },
                ..Default::default()
            },
        ) {
            Ok(result) => result,
            Err(error) => {
                r.warnings.push(Warning::EquilibriumUnavailable {
                    vessel: id.into(),
                    reason: error.to_string(),
                });
                b.vessels.insert(id.into(), v);
                return Ok(());
            }
        };
        r.warnings.push(Warning::DiluteSolventApproximation);
        if self.brine_mode {
            r.warnings.push(Warning::M2DaviesFallback {
                ionic_strength_mol_per_kg: result.ionic_strength_mol_per_kg,
            });
            if result.ionic_strength_mol_per_kg > 0.5 {
                r.warnings.push(Warning::ConcentratedSolutionExtrapolation);
            }
        } else {
            r.warnings.push(Warning::IdealActivity);
        }
        let before_solid = self.solid_info(&v.inventory)?;
        let before_h = self.chemistry.enthalpy(&v.inventory, REFERENCE_K)?;
        let new_inventory = from_mixture(&result.inventory);
        let after_h = self.chemistry.enthalpy(&new_inventory, REFERENCE_K)?;
        let mut release = before_h - after_h;
        if self.brine_mode {
            let delta = self.brine_heat_delta(
                &v,
                &new_inventory,
                REFERENCE_K,
                &EquilibriumSettings::default(),
            );
            release -= delta.unwrap_or(0.0);
            self.record_m2_evaluation(id, &v, &result, delta, r)?;
            r.heat.reaction_release_j -= delta.unwrap_or(0.0);
        } else {
            r.heat.reaction_release_j += release;
        }
        v.inventory = new_inventory;
        let after_solid = self.solid_info(&v.inventory)?;
        if after_solid.0 - before_solid.0 > 1e-8 {
            r.observations.push(Observation {
                vessel: id.into(),
                kind: ObservationKind::PrecipitateAppeared {
                    color: after_solid.1,
                },
            });
        } else if before_solid.0 > 1e-8 && after_solid.0 <= 1e-8 {
            r.observations.push(Observation {
                vessel: id.into(),
                kind: ObservationKind::SolidDisappeared,
            });
        }
        if v.bath_k.is_some() {
            r.heat.bath_j -= release;
        } else {
            v.temperature_k +=
                release / (self.chemistry.cp(&v.inventory)? + v.spec.heat_capacity_j_per_k);
        }
        if v.temperature_k == REFERENCE_K {
            v.equilibrium_ph = Some(result.ph);
        } else {
            r.warnings.push(Warning::EquilibriumOutsideRange {
                vessel: id.into(),
                temperature_k: v.temperature_k,
            });
        }
        b.vessels.insert(id.into(), v);
        Ok(())
    }

    fn solid_info(&self, inventory: &[ChemicalAmount]) -> Result<(f64, Color), LabError> {
        let white = [
            "AgCl",
            "BaSO4",
            "BaSO3",
            "NOHSO4",
            "NaNO3",
            "Mg(OH)2",
            "Ca(OH)2",
            "CaCO3",
            "NaCl",
            "KCl",
            "CaSO4",
            "CaSO4.2H2O",
            "Na2SO4",
            "Na2SO4.10H2O",
            "MgSO4.7H2O",
            "KMgCl3.6H2O",
            "NaHCO3",
            "Na2CO3.10H2O",
        ]
        .iter()
        .map(|f| self.chemistry.species(f, Phase::Solid))
        .collect::<Result<Vec<_>, _>>()?;
        let mut n = 0.0;
        let mut all_white = true;
        for a in inventory
            .iter()
            .filter(|a| a.phase == Phase::Solid && a.mol > 1e-8)
        {
            n += a.mol;
            all_white &= white.contains(&self.chemistry.species(&a.formula, a.phase)?);
        }
        Ok((
            n,
            if all_white && n > 0.0 {
                Color::White
            } else {
                Color::Unspecified
            },
        ))
    }

    fn brine_equilibrium(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        let mut v = self.vessel(b, id)?.clone();
        v.equilibrium_ph = None;
        if self.chemistry.water_mol(&v.inventory)? == 0.0 {
            if v.inventory.iter().any(|a| a.phase == Phase::Aqueous) {
                r.warnings.push(Warning::DryResidueSpeciationUnavailable);
            }
            b.vessels.insert(id.into(), v);
            return Ok(());
        }
        let settings = self
            .equilibrium_settings
            .get(id)
            .cloned()
            .unwrap_or_default();
        let (mut evaluation, solved) = brine_adapter::evaluate(&self.chemistry, id, &v, &settings)?;
        let mut solved = match solved {
            Ok(solution) => solution,
            Err(reason) => {
                if v.temperature_k < evaluation.temperature_range_k[0]
                    || v.temperature_k > evaluation.temperature_range_k[1]
                {
                    r.warnings.push(Warning::EquilibriumOutsideRange {
                        vessel: id.into(),
                        temperature_k: v.temperature_k,
                    });
                }
                evaluation.warnings.push(reason.clone());
                r.warnings.push(Warning::EquilibriumUnavailable {
                    vessel: id.into(),
                    reason,
                });
                r.warnings.push(Warning::EquilibriumEvaluation(evaluation));
                b.vessels.insert(id.into(), v);
                return Ok(());
            }
        };
        if v.bath_k.is_none() {
            // Re-solve composition at the temperature implied by the modeled
            // energy, always using the original material/gas inventory. Bound
            // work, and invalidate pH if this fixed point cannot be reached.
            let incoming = self.chemistry.enthalpy(&v.inventory, v.temperature_k)?
                + v.spec.heat_capacity_j_per_k * (v.temperature_k - REFERENCE_K);
            for _ in 0..40 {
                let inventory = from_mixture(&solved.inventory);
                let delta =
                    self.brine_heat_delta(&v, &inventory, evaluation.temperature_k, &settings);
                let cp = self.chemistry.cp(&inventory)? + v.spec.heat_capacity_j_per_k;
                if cp <= 0.0 {
                    return Err(LabError::Invalid("nonpositive brine heat capacity".into()));
                }
                let next_t = REFERENCE_K + (incoming - delta.unwrap_or(0.0)) / cp;
                if (next_t - evaluation.temperature_k).abs() <= 1e-10 {
                    break;
                }
                if self
                    .temperature_range(id, next_t, v.spec.maximum_temperature_k)
                    .is_err()
                {
                    break;
                }
                let mut trial = v.clone();
                trial.temperature_k = next_t;
                let (next_evaluation, next_solution) =
                    brine_adapter::evaluate(&self.chemistry, id, &trial, &settings)?;
                let Ok(next_solution) = next_solution else {
                    break;
                };
                evaluation = next_evaluation;
                solved = next_solution;
            }
        }
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let before_solid = self.solid_info(&v.inventory)?;
        let new_inventory = from_mixture(&solved.inventory);
        let missing_species = self.chemistry.missing_caloric_data(&new_inventory)?;
        if !missing_species.is_empty() || !(288.15..=308.15).contains(&v.temperature_k) {
            r.warnings
                .push(Warning::UncalibratedBrineCaloricProxy { missing_species });
        }
        // Chemical H is evaluated only when both inventories have source data
        // and the local thermal envelope applies. Gas flow H is not guessed.
        let chemical_delta =
            self.brine_heat_delta(&v, &new_inventory, evaluation.temperature_k, &settings);
        evaluation.reaction_enthalpy_change_j = chemical_delta;
        if chemical_delta.is_none() {
            evaluation.unevaluated_heat_terms.push(
                "Dissolution, crystallization and reaction heat unevaluated (game simplification)"
                    .into(),
            );
            if settings.atmosphere != AtmosphereBoundary::NoExchange {
                evaluation
                    .unevaluated_heat_terms
                    .push("Open-reservoir gas enthalpy and absorption heat unevaluated".into());
            }
            r.warnings.push(Warning::ReactionHeatUnevaluated);
        }
        let old_sensible = self.chemistry.enthalpy(&v.inventory, v.temperature_k)?;
        let new_sensible = self.chemistry.enthalpy(&new_inventory, v.temperature_k)?;
        let thermal_release = old_sensible - new_sensible - chemical_delta.unwrap_or(0.0);
        r.heat.reaction_release_j -= chemical_delta.unwrap_or(0.0);
        v.inventory = new_inventory;
        let after_solid = self.solid_info(&v.inventory)?;
        if after_solid.0 - before_solid.0 > 1e-8 {
            r.observations.push(Observation {
                vessel: id.into(),
                kind: ObservationKind::PrecipitateAppeared {
                    color: after_solid.1,
                },
            });
        } else if before_solid.0 > 1e-8 && after_solid.0 <= 1e-8 {
            r.observations.push(Observation {
                vessel: id.into(),
                kind: ObservationKind::SolidDisappeared,
            });
        }
        let evaluated_temperature = evaluation.temperature_k;
        if v.bath_k.is_some() {
            r.heat.bath_j -= thermal_release;
        } else {
            v.temperature_k +=
                thermal_release / (self.chemistry.cp(&v.inventory)? + v.spec.heat_capacity_j_per_k);
        }
        if (v.temperature_k - evaluated_temperature).abs() <= 1e-10 {
            v.equilibrium_ph = Some(solved.ph);
        } else {
            evaluation.evaluated = false;
            evaluation.warnings.push("Composition evaluated at preceding temperature; thermal shift invalidated current equilibrium/pH".into());
            r.warnings.push(Warning::EquilibriumUnavailable {
                vessel: id.into(),
                reason: "thermal shift requires a new equilibrium evaluation".into(),
            });
        }
        r.warnings.push(Warning::EquilibriumEvaluation(evaluation));
        b.vessels.insert(id.into(), v);
        Ok(())
    }

    fn brine_heat_delta(
        &self,
        source: &Vessel,
        inventory: &[ChemicalAmount],
        target_k: f64,
        settings: &EquilibriumSettings,
    ) -> Option<f64> {
        if settings.atmosphere == AtmosphereBoundary::NoExchange
            && (288.15..=308.15).contains(&source.temperature_k)
            && (288.15..=308.15).contains(&target_k)
        {
            self.chemistry
                .reference_formation_h(&source.inventory)
                .zip(self.chemistry.reference_formation_h(inventory))
                .map(|(before, after)| after - before)
        } else {
            None
        }
    }

    fn evaporate(
        &self,
        b: &mut Bench,
        id: &str,
        mol: f64,
        external: bool,
        r: &mut StepResult,
    ) -> Result<f64, LabError> {
        nonnegative(mol, "evaporation mol")?;
        let mut v = self.vessel(b, id)?.clone();
        let mut inventory = self.chemistry.mixture(&v.inventory)?;
        let before_content_h = self.chemistry.enthalpy(&v.inventory, v.temperature_k)?;
        let water = self.chemistry.species("H2O", Phase::Liquid)?;
        let available = inventory.amount(&water).0;
        if mol > available {
            return Err(LabError::Invalid(
                "evaporation exceeds solvent inventory".into(),
            ));
        }
        if mol == 0.0 {
            return Ok(0.0);
        }
        inventory
            .set_amount(
                water,
                chemifacta_core::units::AmountOfSubstance(available - mol),
            )
            .map_err(core_error)?;
        let liquid = vec![ChemicalAmount {
            formula: "H2O".into(),
            phase: Phase::Liquid,
            mol,
        }];
        let gas = vec![ChemicalAmount {
            formula: "H2O".into(),
            phase: Phase::Gas,
            mol,
        }];
        let gas_h = self.chemistry.enthalpy(&gas, v.temperature_k)?;
        let latent = gas_h - self.chemistry.enthalpy(&liquid, v.temperature_k)?;
        finite(latent, "latent heat")?;
        b.escaped.extend(gas);
        b.escaped = self.chemistry.normalize(&b.escaped)?;
        b.escaped_enthalpy_j += gas_h;
        v.inventory = from_mixture(&inventory);
        if self.brine_mode
            && mol == available
            && v.inventory.iter().any(|a| a.phase == Phase::Aqueous)
        {
            r.warnings.push(Warning::DryResidueCaloricProxy);
            let after_content_h = self.chemistry.enthalpy(&v.inventory, v.temperature_k)?;
            let caloric_shift = after_content_h + gas_h - before_content_h - latent;
            if external {
                // Prescribed isothermal Dry: external source also compensates
                // the explicitly unevaluated dry-residue caloric-model switch.
                r.heat.external_evaporation_j += caloric_shift;
            } else {
                v.temperature_k -= caloric_shift
                    / (self.chemistry.cp(&v.inventory)? + v.spec.heat_capacity_j_per_k);
            }
        }
        v.equilibrium_ph = None;
        b.vessels.insert(id.into(), v);
        r.heat.latent_j += latent;
        if external {
            r.heat.external_evaporation_j += latent;
        }
        r.warnings
            .push(Warning::PrescribedEvaporationNoGasEquilibrium);
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::SolventLevelFell,
        });
        Ok(latent)
    }

    fn tick(
        &self,
        b: &mut Bench,
        dt: f64,
        r: &mut StepResult,
        mut idle: Option<&mut std::collections::BTreeMap<String, Vec<Warning>>>,
    ) -> Result<(), LabError> {
        let ids: Vec<_> = b.vessels.keys().cloned().collect();
        for id in ids {
            if let Some(warnings) = idle.as_deref().and_then(|m| m.get(&id)) {
                r.warnings.extend(warnings.iter().cloned());
                continue;
            }
            let watched = match idle {
                Some(_) => Some((
                    self.vessel(b, &id)?.clone(),
                    heat_bits(&r.heat),
                    r.warnings.len(),
                    r.measurements.len(),
                    r.observations.len(),
                    r.indicator.is_some(),
                    b.escaped.clone(),
                    b.escaped_enthalpy_j.to_bits(),
                )),
                None => None,
            };
            let mut heater_power = 0.0;
            let mut latent_power = 0.0;
            for h in b
                .heaters
                .values()
                .filter(|h| h.vessel.as_ref() == Some(&id))
            {
                heater_power += h.power_w;
                latent_power += h.power_w * h.evaporation_fraction;
            }
            let old = self.vessel(b, &id)?.clone();
            let unit_liquid = vec![ChemicalAmount {
                formula: "H2O".into(),
                phase: Phase::Liquid,
                mol: 1.0,
            }];
            let unit_gas = vec![ChemicalAmount {
                phase: Phase::Gas,
                ..unit_liquid[0].clone()
            }];
            let latent_per_mol = self.chemistry.enthalpy(&unit_gas, old.temperature_k)?
                - self.chemistry.enthalpy(&unit_liquid, old.temperature_k)?;
            let n =
                (latent_power * dt / latent_per_mol).min(self.chemistry.water_mol(&old.inventory)?);
            let latent = self.evaporate(b, &id, n, false, r)?;
            let mut v = self.vessel(b, &id)?.clone();
            let cp = self.chemistry.cp(&v.inventory)? + v.spec.heat_capacity_j_per_k;
            let sensible_power = heater_power - latent / dt;
            let ua = v.spec.ambient_conductance_w_per_k;
            let t = if let Some(bath) = v.bath_k {
                bath
            } else if ua == 0.0 {
                v.temperature_k + sensible_power * dt / cp
            } else {
                let decay = -(-ua * dt / cp).exp_m1();
                v.temperature_k
                    + ((b.ambient_temperature_k - v.temperature_k) + sensible_power / ua) * decay
            };
            let sensible_change = cp * (t - v.temperature_k);
            let ambient = if v.bath_k.is_some() {
                ua * (b.ambient_temperature_k - v.temperature_k) * dt
            } else {
                sensible_change - sensible_power * dt
            };
            r.heat.heater_j += heater_power * dt;
            r.heat.ambient_j += ambient;
            if v.bath_k.is_some() {
                r.heat.bath_j += sensible_change - sensible_power * dt - ambient;
            }
            v.temperature_k = t;
            v.equilibrium_ph = None;
            self.temperature_range(&id, t, v.spec.maximum_temperature_k)?;
            b.vessels.insert(id.clone(), v);
            self.equilibrium(b, &id, r)?;
            if let (
                Some(memo),
                Some((
                    old,
                    heat,
                    warnings,
                    measurements,
                    observations,
                    indicator,
                    escaped,
                    escaped_h,
                )),
            ) = (idle.as_deref_mut(), watched)
                && same_bits(&old, self.vessel(b, &id)?)
                && heat_bits(&r.heat) == heat
                && r.measurements.len() == measurements
                && r.observations.len() == observations
                && r.indicator.is_some() == indicator
                && b.escaped == escaped
                && b.escaped_enthalpy_j.to_bits() == escaped_h
            {
                memo.insert(id.clone(), r.warnings[warnings..].to_vec());
            }
        }
        Ok(())
    }

    fn temperature_range(&self, id: &str, t: f64, maximum: f64) -> Result<(), LabError> {
        if self.brine_mode {
            // Numerical/material guard for the explicitly uncalibrated caloric
            // proxy, independent of the narrower chemical-data validity.
            if t.is_finite() && maximum.is_finite() && (200.0..=500.0).contains(&t) && t <= maximum
            {
                return Ok(());
            }
            return Err(LabError::Temperature {
                vessel: id.into(),
                temperature_k: t,
            });
        }
        thermal_range(id, t, maximum)
    }
}

/// Every heat-ledger term, bit for bit.
fn heat_bits(h: &HeatLedger) -> [u64; 9] {
    [
        h.before_j.to_bits(),
        h.after_j.to_bits(),
        h.heater_j.to_bits(),
        h.ambient_j.to_bits(),
        h.bath_j.to_bits(),
        h.external_evaporation_j.to_bits(),
        h.latent_j.to_bits(),
        h.reaction_release_j.to_bits(),
        h.residual_j.to_bits(),
    ]
}

/// The same vessel state bit for bit (signed zeros and all).
fn same_bits(a: &Vessel, b: &Vessel) -> bool {
    a.spec == b.spec
        && a.mixed == b.mixed
        && a.temperature_k.to_bits() == b.temperature_k.to_bits()
        && a.bath_k.map(f64::to_bits) == b.bath_k.map(f64::to_bits)
        && a.equilibrium_ph.map(f64::to_bits) == b.equilibrium_ph.map(f64::to_bits)
        && a.inventory.len() == b.inventory.len()
        && a.inventory.iter().zip(&b.inventory).all(|(x, y)| {
            x.formula == y.formula && x.phase == y.phase && x.mol.to_bits() == y.mol.to_bits()
        })
}

fn selected(phase: Phase, selection: Selection) -> bool {
    match selection {
        Selection::Liquid => matches!(phase, Phase::Liquid | Phase::Aqueous),
        Selection::Solid => phase == Phase::Solid,
        Selection::Suspension => phase != Phase::Gas,
    }
}

fn fraction(value: f64) -> Result<(), LabError> {
    finite(value, "fraction")?;
    if (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(LabError::Invalid(
            "fraction must be between zero and one".into(),
        ))
    }
}

fn thermal_range(id: &str, t: f64, maximum: f64) -> Result<(), LabError> {
    if t.is_finite() && maximum.is_finite() && (288.15..=308.15).contains(&t) && t <= maximum {
        Ok(())
    } else {
        Err(LabError::Temperature {
            vessel: id.into(),
            temperature_k: t,
        })
    }
}

fn check_conservation(
    before: &ConservedTotals,
    after: &ConservedTotals,
    brine: bool,
) -> Result<(), LabError> {
    for key in before.elements_mol.keys().chain(after.elements_mol.keys()) {
        let a = before.elements_mol.get(key).copied().unwrap_or(0.0);
        let b = after.elements_mol.get(key).copied().unwrap_or(0.0);
        let tolerance = if brine {
            2e-9 + 2e-9 * a.abs().max(b.abs())
        } else {
            1e-10 + 2e-10 * a.abs().max(b.abs())
        };
        if (a - b).abs() > tolerance {
            return Err(LabError::Conservation(key.clone()));
        }
    }
    if (before.charge_c - after.charge_c).abs() > 2e-7 {
        return Err(LabError::Conservation("charge".into()));
    }
    Ok(())
}
