//! POLY1c resin & wood-distillation bench:
//! wood destructive distillation (broadleaf vs conifer), methanol oxidation to
//! formalin over copper, hexamethylenetetramine synthesis, coal-tar & synthetic
//! phenol recovery (no unlock), phenolic resol & novolak + hexa curing
//! (Bakelite), milk casein coagulation & 20% formalin hardening (Galalith),
//! plus solvent, heat and mechanical/dielectric/density measurements.
//!
//! All chemistry is delegated to `chemifacta_core::resin`; true compositions
//! stay in `Warning::Resin`, redacted by `StepResult::player_view`. Refusals
//! return `LabError::Invalid("resin:<code>")`.

use std::collections::BTreeMap;

use chemifacta_core::{
    organic::OrganicLot,
    resin::{self as core, ResinError, Tables, data, view},
};
use serde::{Deserialize, Serialize};

use crate::{
    Bench, Calibration, Instrument, InstrumentKind, Lab, LabError, Operation, StepResult, Unit,
    instruments::measure,
};

pub const MODEL_TAG: &str = "POLY1c-resin-bench-Hawley1914-Baekeland1909-NBS216-Dahlberg1918";

pub const BROADLEAF_WOOD: &str = "resin-broadleaf-wood";
pub const CONIFER_WOOD: &str = "resin-conifer-wood";
pub const METHANOL: &str = "resin-methanol";
pub const OXYGEN: &str = "resin-oxygen";
pub const WATER: &str = "resin-water";
pub const COAL_TAR_OIL: &str = "resin-coal-tar-oil";
pub const BENZENE: &str = "resin-benzene";
pub const PHENOL: &str = "resin-phenol";
pub const FORMALIN: &str = "resin-formalin";
pub const FORMALIN_20: &str = "resin-formalin-20";
pub const AMMONIA: &str = "resin-ammonia";
pub const SKIM_MILK: &str = "resin-skim-milk";
pub const NAOH: &str = "resin-naoh";
pub const H2SO4: &str = "resin-h2so4";
pub const ACETIC_ACID: &str = "resin-acetic-acid";
pub const WOOD_FLOUR: &str = "resin-wood-flour";
pub const HEXA: &str = "resin-hexa";

pub const BALANCE: &str = "resin-balance";
pub const THERMOMETER: &str = "resin-thermometer";
pub const TENSILE_METER: &str = "resin-tensile-tester";
pub const ELECTROMETER: &str = "resin-electrometer";
pub const ABSORPTION_METER: &str = "resin-water-absorption";
pub const DENSITY_METER: &str = "resin-density-meter";

/// Redacted backend truth of a resin bench step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResinEvaluation {
    pub operation: String,
    pub materials: BTreeMap<String, String>,
    pub fed_reagent_elements: BTreeMap<String, f64>,
}

impl ResinEvaluation {
    /// Positive elemental adjustments for external reagents consumed in multi-step
    /// synthetic verification reactions (e.g. sulfonation-fusion reagents).
    pub fn atmosphere_exchange(&self) -> impl Iterator<Item = (&String, f64)> {
        self.fed_reagent_elements.iter().map(|(k, v)| (k, *v))
    }
}

/// What the player observes on the resin bench (no true composition or text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResinObservation {
    pub lot: String,
    pub trial: String,
    pub appearance_code: String,
    pub verdict_code: String,
    pub density_measured: bool,
}

pub fn data_fingerprint() -> String {
    let tables = include_str!("../../../data/resin/resin-tables.toml");
    let settings = include_str!("../../../data/resin/resin.toml");
    let rxns = include_str!("../../../data/organic/resin-reactions.toml");
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in tables.bytes().chain(settings.bytes()).chain(rxns.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    format!("POLY1c-data-fnv1a64:{hash:016x}")
}

pub(crate) fn resin_err(e: ResinError) -> LabError {
    let code = match e {
        ResinError::Refused(c) => c,
        ResinError::Data(_) | ResinError::Organic(_) => "bad",
    };
    LabError::Invalid(format!("resin:{code}"))
}

pub fn refusal_code(error: &LabError) -> Option<&str> {
    match error {
        LabError::Invalid(msg) => msg.strip_prefix("resin:"),
        _ => None,
    }
}

fn tables() -> Result<Tables, LabError> {
    Tables::builtin().map_err(resin_err)
}

fn settings() -> Result<&'static data::Settings, LabError> {
    data::settings().map_err(resin_err)
}

fn refusal(code: &'static str) -> LabError {
    resin_err(ResinError::Refused(code))
}

fn instrument(kind: InstrumentKind, resolution: f64, random_half_width: f64) -> Instrument {
    Instrument {
        kind,
        resolution,
        random_half_width,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    }
}

/// Standard POLY1c resin bench [provisional stocks & instruments].
pub fn standard_bench() -> Result<Bench, LabError> {
    let t = tables()?;
    let s = settings()?;
    let st = &s.bench;
    let ins = &s.instruments;
    let mut bench = Bench::default();
    let stocks = [
        (
            BROADLEAF_WOOD,
            core::wood_lot(true, st.broadleaf_wood_kg, "bench-stock", &t),
        ),
        (
            CONIFER_WOOD,
            core::wood_lot(false, st.conifer_wood_kg, "bench-stock", &t),
        ),
        (
            METHANOL,
            core::methanol_lot(st.methanol_kg, "bench-stock", &t),
        ),
        (
            OXYGEN,
            core::oxygen_lot(st.oxygen_gas_kg, "bench-stock", &t),
        ),
        (WATER, core::water_lot(10.0, "bench-stock", &t)),
        (
            COAL_TAR_OIL,
            core::coal_tar_oil_lot(st.coal_tar_oil_kg, "bench-stock", &t),
        ),
        (BENZENE, core::benzene_lot(st.benzene_kg, "bench-stock", &t)),
        (PHENOL, core::phenol_lot(st.phenol_kg, "bench-stock", &t)),
        (
            FORMALIN,
            core::formalin_lot(st.formalin_kg, 0.375, 0.12, "bench-stock", &t),
        ),
        (
            FORMALIN_20,
            core::formalin_lot(st.formalin_kg, 0.20, 0.06, "bench-stock", &t),
        ),
        (
            AMMONIA,
            core::ammonia_aq_lot(st.ammonia_aq_kg, 0.25, "bench-stock", &t),
        ),
        (
            SKIM_MILK,
            core::skim_milk_lot(st.skim_milk_kg, "bench-stock", &t),
        ),
        (
            NAOH,
            core::naoh_aq_lot(st.naoh_aq_kg, 0.10, "bench-stock", &t),
        ),
        (
            H2SO4,
            core::h2so4_aq_lot(st.h2so4_aq_kg, 0.20, "bench-stock", &t),
        ),
        (
            ACETIC_ACID,
            core::acetic_acid_lot(st.acetic_acid_kg, "bench-stock", &t),
        ),
        (
            WOOD_FLOUR,
            core::wood_flour_lot(st.wood_flour_kg, "bench-stock", &t),
        ),
        (HEXA, core::hexa_lot(0.5, "bench-stock", &t)),
    ];
    for (id, lot) in stocks {
        bench
            .organic_lots
            .insert(id.into(), lot.map_err(resin_err)?);
    }
    bench.instruments.insert(
        BALANCE.into(),
        instrument(
            InstrumentKind::Balance,
            ins.balance_resolution_kg,
            ins.balance_random_kg,
        ),
    );
    bench.instruments.insert(
        THERMOMETER.into(),
        instrument(
            InstrumentKind::Thermometer,
            ins.thermometer_resolution_k,
            ins.thermometer_random_k,
        ),
    );
    bench.instruments.insert(
        TENSILE_METER.into(),
        instrument(
            InstrumentKind::Balance,
            ins.tensile_resolution_pa,
            ins.tensile_random_pa,
        ),
    );
    bench.instruments.insert(
        ELECTROMETER.into(),
        instrument(InstrumentKind::Voltmeter, 1.0e9, 4.0e9),
    );
    bench.instruments.insert(
        ABSORPTION_METER.into(),
        instrument(
            InstrumentKind::Balance,
            ins.absorption_resolution_pct / 100.0,
            ins.absorption_random_pct / 100.0,
        ),
    );
    bench.instruments.insert(
        DENSITY_METER.into(),
        instrument(InstrumentKind::Hydrometer, 10.0, 10.0),
    );
    Ok(bench)
}

pub fn resin_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_resin(standard_bench()?, seed)
}

fn lot<'a>(b: &'a Bench, id: &str) -> Result<&'a OrganicLot, LabError> {
    b.organic_lots.get(id).ok_or_else(|| refusal("missing"))
}

fn empty(b: &Bench, ids: &[&str]) -> Result<(), LabError> {
    for i in 0..ids.len() {
        for j in i + 1..ids.len() {
            if ids[i] == ids[j] {
                return Err(refusal("container"));
            }
        }
    }
    for id in ids {
        if id.trim().is_empty() || b.organic_lots.contains_key(*id) {
            return Err(refusal("container"));
        }
    }
    Ok(())
}

struct Plan {
    next: Bench,
    duration_s: f64,
    measurements: Vec<crate::Measurement>,
    observations: Vec<crate::Observation>,
    evaluation: ResinEvaluation,
}

struct BenchBuilder {
    next: Bench,
    materials: BTreeMap<String, String>,
    fed_reagent_elements: BTreeMap<String, f64>,
}

impl BenchBuilder {
    fn new(b: &Bench) -> Self {
        Self {
            next: b.clone(),
            materials: BTreeMap::new(),
            fed_reagent_elements: BTreeMap::new(),
        }
    }
    fn put(&mut self, id: &str, lot: OrganicLot) {
        self.materials.insert(id.into(), lot.material.clone());
        self.next.organic_lots.insert(id.into(), lot);
    }
    fn keep_rest(&mut self, from: &str, used_kg: f64, t: &Tables) -> Result<OrganicLot, LabError> {
        let src = self
            .next
            .organic_lots
            .remove(from)
            .ok_or_else(|| refusal("missing"))?;
        let (taken, rest) = core::take_kg(&src, used_kg, t).map_err(resin_err)?;
        if let Some(r) = rest {
            self.put(from, r);
        }
        Ok(taken)
    }
}

fn appearance_token(code: view::AppearanceCode) -> &'static str {
    match code {
        view::AppearanceCode::TimberBillet => "timber_billet",
        view::AppearanceCode::ClearLiquid => "clear_liquid",
        view::AppearanceCode::DarkTarryLiquid => "dark_tarry_liquid",
        view::AppearanceCode::BlackCharcoal => "black_charcoal",
        view::AppearanceCode::MilkyLiquid => "milky_liquid",
        view::AppearanceCode::WhitePowder => "white_powder",
        view::AppearanceCode::ResinViscousA => "resin_viscous_a",
        view::AppearanceCode::ResinBrittleB => "resin_brittle_b",
        view::AppearanceCode::ResinFusibleSolid => "resin_fusible_solid",
        view::AppearanceCode::ResinInfusibleAmber => "resin_infusible_amber",
        view::AppearanceCode::ResinMoldedDense => "resin_molded_dense",
        view::AppearanceCode::ResinSpongyFoamed => "resin_spongy_foamed",
        view::AppearanceCode::ResinCharred => "resin_charred",
        view::AppearanceCode::CaseinHornHard => "casein_horn_hard",
        view::AppearanceCode::CaseinUnhardenedMass => "casein_unhardened_mass",
        view::AppearanceCode::CrystallineSalt => "crystalline_salt",
    }
}

fn verdict_token_opt(q: Option<view::CureQualityCode>) -> &'static str {
    match q {
        Some(view::CureQualityCode::StageAOrUncured) => "stage_a",
        Some(view::CureQualityCode::StageBIntermediate) => "stage_b",
        Some(view::CureQualityCode::FusibleNovolak) => "fusible_novolak",
        Some(view::CureQualityCode::StageCDensePure) => "stage_c_pure",
        Some(view::CureQualityCode::StageCMoldedFilled) => "stage_c_filled",
        Some(view::CureQualityCode::StageCFoamedPorous) => "stage_c_foamed",
        Some(view::CureQualityCode::StageCBrittleExcessHexa) => "stage_c_brittle_hexa",
        Some(view::CureQualityCode::StageCOverheatedCharred) => "stage_c_overheated",
        Some(view::CureQualityCode::CaseinUnhardened) => "casein_unhardened",
        Some(view::CureQualityCode::CaseinHardenedGalalith) => "casein_galalith",
        None => "none",
    }
}

fn obs(
    lot_id: &str,
    trial: &str,
    state: view::QualitativeState,
    verdict_override: Option<&str>,
    density_measured: bool,
) -> crate::Observation {
    crate::Observation {
        vessel: lot_id.into(),
        kind: crate::ObservationKind::Resin(ResinObservation {
            lot: lot_id.into(),
            trial: trial.into(),
            appearance_code: appearance_token(state.appearance).into(),
            verdict_code: verdict_override
                .unwrap_or_else(|| verdict_token_opt(state.quality))
                .into(),
            density_measured,
        }),
    }
}

fn plan(b: &Bench, op: &Operation, rng: &mut u64) -> Result<Plan, LabError> {
    let t = tables()?;
    let s = settings()?;
    let mut pb = BenchBuilder::new(b);
    let mut measurements = Vec::new();
    let mut observations = Vec::new();
    let duration_s;

    match op {
        Operation::PourResin { from, to, mass_kg } => {
            if from == to {
                return Err(refusal("container"));
            }
            let src = lot(b, from)?;
            let mut dest_existing = b.organic_lots.get(to).cloned();
            if let Some(d) = &dest_existing
                && !core::pours_together(d, src)
            {
                return Err(refusal("pour"));
            }
            let taken = pb.keep_rest(from, *mass_kg, &t)?;
            let taken_kg = t.mass_kg(&taken).map_err(resin_err)?;
            let out = if let Some(d) = dest_existing.take() {
                d.merged(&taken, &t.ledger, &t.elements)
                    .map_err(|e| resin_err(e.into()))?
            } else {
                taken
            };
            pb.put(to, out);
            duration_s = s.time.pour_s;
            let bal = b
                .instruments
                .get(BALANCE)
                .ok_or_else(|| refusal("instrument"))?;
            measurements.push(measure(
                taken_kg,
                Unit::Kilogram,
                to,
                BALANCE,
                b.elapsed_s + duration_s,
                bal,
                rng,
            )?);
        }
        Operation::WeighResin { lot: id } => {
            let kg = t.mass_kg(lot(b, id)?).map_err(resin_err)?;
            duration_s = s.time.weigh_s;
            let bal = b
                .instruments
                .get(BALANCE)
                .ok_or_else(|| refusal("instrument"))?;
            measurements.push(measure(
                kg,
                Unit::Kilogram,
                id,
                BALANCE,
                b.elapsed_s + duration_s,
                bal,
                rng,
            )?);
        }
        Operation::DistillWoodResin {
            wood,
            wood_kg,
            temperature_k,
            charcoal_to,
            pyroligneous_to,
            tar_to,
            gas_to,
        } => {
            empty(b, &[charcoal_to, pyroligneous_to, tar_to, gas_to])?;
            let w_src = lot(b, wood)?;
            let res = core::wood_distill(w_src, *wood_kg, *temperature_k, &t).map_err(resin_err)?;
            let _ = pb.keep_rest(wood, *wood_kg, &t)?;
            pb.put(charcoal_to, res.charcoal);
            pb.put(pyroligneous_to, res.pyroligneous_acid);
            pb.put(tar_to, res.wood_tar);
            pb.put(gas_to, res.gas);
            duration_s = s.time.distill_wood_s;
            let thm = b
                .instruments
                .get(THERMOMETER)
                .ok_or_else(|| refusal("instrument"))?;
            measurements.push(measure(
                *temperature_k,
                Unit::Kelvin,
                charcoal_to,
                THERMOMETER,
                b.elapsed_s + duration_s,
                thm,
                rng,
            )?);
        }
        Operation::OxidizeMethanolResin {
            methanol,
            methanol_kg,
            oxygen,
            oxygen_kg,
            water,
            water_kg,
            copper_catalyst,
            temperature_k,
            formalin_to,
            offgas_to,
        } => {
            empty(b, &[formalin_to, offgas_to])?;
            let m_src = lot(b, methanol)?;
            let o_src = lot(b, oxygen)?;
            let w_opt = if *water_kg > 0.0 {
                Some((lot(b, water)?, *water_kg))
            } else {
                None
            };
            let res = core::oxidize_methanol(
                (m_src, *methanol_kg),
                (o_src, *oxygen_kg),
                w_opt,
                *copper_catalyst,
                *temperature_k,
                &t,
            )
            .map_err(resin_err)?;
            let _ = pb.keep_rest(methanol, *methanol_kg, &t)?;
            let _ = pb.keep_rest(oxygen, *oxygen_kg, &t)?;
            if *water_kg > 0.0 {
                let _ = pb.keep_rest(water, *water_kg, &t)?;
            }
            pb.put(formalin_to, res.formalin);
            pb.put(offgas_to, res.offgas);
            duration_s = s.time.oxidize_methanol_s;
        }
        Operation::MakeHexaResin {
            formalin,
            formalin_kg,
            ammonia,
            ammonia_kg,
            hexa_to,
            liquor_to,
        } => {
            empty(b, &[hexa_to, liquor_to])?;
            let res = core::make_hexa(
                lot(b, formalin)?,
                *formalin_kg,
                lot(b, ammonia)?,
                *ammonia_kg,
                &t,
            )
            .map_err(resin_err)?;
            let _ = pb.keep_rest(formalin, *formalin_kg, &t)?;
            let _ = pb.keep_rest(ammonia, *ammonia_kg, &t)?;
            pb.put(hexa_to, res.hexa);
            pb.put(liquor_to, res.mother_liquor);
            duration_s = s.time.make_hexa_s;
        }
        Operation::ExtractTarPhenolResin {
            oil,
            oil_kg,
            naoh,
            naoh_kg,
            phenoxide_to,
            raffinate_to,
        } => {
            empty(b, &[phenoxide_to, raffinate_to])?;
            let res = core::extract_tar_phenol(lot(b, oil)?, *oil_kg, lot(b, naoh)?, *naoh_kg, &t)
                .map_err(resin_err)?;
            let _ = pb.keep_rest(oil, *oil_kg, &t)?;
            let _ = pb.keep_rest(naoh, *naoh_kg, &t)?;
            pb.put(phenoxide_to, res.phenoxide_liquor);
            pb.put(raffinate_to, res.raffinate);
            duration_s = s.time.extract_phenol_s;
        }
        Operation::AcidifyPhenoxideResin {
            phenoxide,
            phenoxide_kg,
            acid,
            acid_kg,
            phenol_to,
            liquor_to,
        } => {
            empty(b, &[phenol_to, liquor_to])?;
            let res = core::acidify_phenoxide(
                lot(b, phenoxide)?,
                *phenoxide_kg,
                lot(b, acid)?,
                *acid_kg,
                &t,
            )
            .map_err(resin_err)?;
            let _ = pb.keep_rest(phenoxide, *phenoxide_kg, &t)?;
            let _ = pb.keep_rest(acid, *acid_kg, &t)?;
            pb.put(phenol_to, res.phenol);
            pb.put(liquor_to, res.spent_liquor);
            duration_s = s.time.extract_phenol_s;
        }
        Operation::SynthesizePhenolResin {
            benzene,
            benzene_kg,
            fusion_temperature_k,
            fusion_pressure_pa,
            phenol_to,
            byproduct_to,
        } => {
            empty(b, &[phenol_to, byproduct_to])?;
            let res = core::synthesize_phenol_from_benzene(
                lot(b, benzene)?,
                *benzene_kg,
                *fusion_temperature_k,
                *fusion_pressure_pa,
                &t,
            )
            .map_err(resin_err)?;
            let _ = pb.keep_rest(benzene, *benzene_kg, &t)?;
            pb.fed_reagent_elements = res
                .reagents_fed
                .element_mol(&t.ledger, &t.elements)
                .map_err(|e| resin_err(e.into()))?;
            pb.put(phenol_to, res.phenol);
            pb.put(byproduct_to, res.byproduct_cake_and_liquor);
            duration_s = s.time.synthetic_phenol_step_s * 5.0;
        }
        Operation::CondensePhenolicResin {
            phenol,
            phenol_kg,
            formalin,
            formalin_kg,
            catalyst,
            temperature_k,
            resin_to,
            liquor_to,
        } => {
            empty(b, &[resin_to, liquor_to])?;
            let res = core::condense_phenolic(
                lot(b, phenol)?,
                *phenol_kg,
                lot(b, formalin)?,
                *formalin_kg,
                *catalyst,
                *temperature_k,
                &t,
            )
            .map_err(resin_err)?;
            let _ = pb.keep_rest(phenol, *phenol_kg, &t)?;
            let _ = pb.keep_rest(formalin, *formalin_kg, &t)?;
            pb.put(resin_to, res.resin);
            pb.put(liquor_to, res.condensate_liquor);
            duration_s = s.time.condense_resin_s;
        }
        Operation::CompoundPhenolicResin {
            resin,
            resin_kg,
            filler,
            filler_kg,
            hexa,
            hexa_kg,
            to,
        } => {
            empty(b, &[to])?;
            let f_arg = match filler {
                Some(f_id) => Some((lot(b, f_id)?, *filler_kg)),
                None => None,
            };
            let h_arg = match hexa {
                Some(h_id) => Some((lot(b, h_id)?, *hexa_kg)),
                None => None,
            };
            let mixed = core::compound_phenolic(lot(b, resin)?, *resin_kg, f_arg, h_arg, &t)
                .map_err(resin_err)?;
            let _ = pb.keep_rest(resin, *resin_kg, &t)?;
            if let Some(f_id) = filler {
                let _ = pb.keep_rest(f_id, *filler_kg, &t)?;
            }
            if let Some(h_id) = hexa {
                let _ = pb.keep_rest(h_id, *hexa_kg, &t)?;
            }
            pb.put(to, mixed);
            duration_s = s.time.compound_s;
        }
        Operation::CurePhenolicResin {
            mix,
            temperature_k,
            pressure_pa,
            minutes,
            offgas_to,
        } => {
            empty(b, &[offgas_to])?;
            let src = pb
                .next
                .organic_lots
                .remove(mix)
                .ok_or_else(|| refusal("missing"))?;
            let res = core::cure_phenolic(&src, *temperature_k, *pressure_pa, *minutes, &t)
                .map_err(resin_err)?;
            let state = view::classify_lot(&res.product, &t).map_err(resin_err)?;
            pb.put(mix, res.product);
            pb.put(offgas_to, res.offgas_or_condensate);
            duration_s = s.time.cure_setup_s + minutes * 60.0;
            let thm = b
                .instruments
                .get(THERMOMETER)
                .ok_or_else(|| refusal("instrument"))?;
            measurements.push(measure(
                *temperature_k,
                Unit::Kelvin,
                mix,
                THERMOMETER,
                b.elapsed_s + duration_s,
                thm,
                rng,
            )?);
            observations.push(obs(mix, "cure", state, None, false));
        }
        Operation::CoagulateMilkResin {
            milk,
            milk_kg,
            coagulant,
            acid,
            acid_kg,
            temperature_k,
            casein_to,
            whey_to,
        } => {
            empty(b, &[casein_to, whey_to])?;
            let a_arg = match acid {
                Some(a_id) => Some((lot(b, a_id)?, *acid_kg)),
                None => None,
            };
            let res = core::coagulate_milk(
                lot(b, milk)?,
                *milk_kg,
                *coagulant,
                a_arg,
                *temperature_k,
                &t,
            )
            .map_err(resin_err)?;
            let _ = pb.keep_rest(milk, *milk_kg, &t)?;
            if let Some(a_id) = acid {
                let _ = pb.keep_rest(a_id, *acid_kg, &t)?;
            }
            pb.put(casein_to, res.dry_casein);
            pb.put(whey_to, res.whey);
            duration_s = s.time.coagulate_milk_s;
        }
        Operation::HardenCaseinResin {
            casein,
            casein_kg,
            formalin,
            formalin_kg,
            days,
            temperature_k,
            plastic_to,
            bath_to,
        } => {
            empty(b, &[plastic_to, bath_to])?;
            let res = core::harden_casein(
                lot(b, casein)?,
                *casein_kg,
                lot(b, formalin)?,
                *formalin_kg,
                *days,
                *temperature_k,
                &t,
            )
            .map_err(resin_err)?;
            let _ = pb.keep_rest(casein, *casein_kg, &t)?;
            let _ = pb.keep_rest(formalin, *formalin_kg, &t)?;
            let state = view::classify_lot(&res.plastic, &t).map_err(resin_err)?;
            pb.put(plastic_to, res.plastic);
            pb.put(bath_to, res.spent_bath);
            duration_s = days * 86_400.0;
            observations.push(obs(plastic_to, "harden", state, None, true));
        }
        Operation::TestResinSolvent { lot: id, solvent } => {
            let l = lot(b, id)?;
            let state = view::classify_lot(l, &t).map_err(resin_err)?;
            let verdict = view::test_solvent(l, *solvent, &t).map_err(resin_err)?;
            let code = match verdict {
                view::SolventVerdict::DissolvesCompletely => "dissolves",
                view::SolventVerdict::SwellsAndSoftens => "swells_softens",
                view::SolventVerdict::PartiallySoluble => "partially_soluble",
                view::SolventVerdict::InsolubleResists => "insoluble",
            };
            duration_s = s.time.test_solvent_s;
            observations.push(obs(id, "solvent", state, Some(code), false));
        }
        Operation::TestResinHeat {
            lot: id,
            temperature_k,
        } => {
            let l = lot(b, id)?;
            let state = view::classify_lot(l, &t).map_err(resin_err)?;
            let verdict = view::test_heat(l, *temperature_k, &t).map_err(resin_err)?;
            let code = match verdict {
                view::HeatVerdict::MeltsFusibly => "melts_fusibly",
                view::HeatVerdict::SoftensThenSetsHard => "softens_then_sets",
                view::HeatVerdict::InfusibleRigid => "infusible_rigid",
                view::HeatVerdict::SoftensSlightlyCharsHighHeat => "softens_then_chars",
                view::HeatVerdict::CharsAndCracks => "chars_and_cracks",
                view::HeatVerdict::LiquorBoilsOrSteams => "boils_or_steams",
            };
            duration_s = s.time.test_heat_s;
            let thm = b
                .instruments
                .get(THERMOMETER)
                .ok_or_else(|| refusal("instrument"))?;
            measurements.push(measure(
                *temperature_k,
                Unit::Kelvin,
                id,
                THERMOMETER,
                b.elapsed_s + duration_s,
                thm,
                rng,
            )?);
            observations.push(obs(id, "heat", state, Some(code), false));
        }
        Operation::MeasureResinPiece { lot: id } => {
            let l = lot(b, id)?;
            let state = view::classify_lot(l, &t).map_err(resin_err)?;
            let m = core::measure_piece(l, &t).map_err(resin_err)?;
            duration_s = s.time.test_water_s + s.time.test_mechanical_s + s.time.test_dielectric_s;
            let t_at = b.elapsed_s + duration_s;

            let abs_m = b
                .instruments
                .get(ABSORPTION_METER)
                .ok_or_else(|| refusal("instrument"))?;
            measurements.push(measure(
                m.water_24h_percent / 100.0,
                Unit::Fraction,
                id,
                ABSORPTION_METER,
                t_at,
                abs_m,
                rng,
            )?);

            if let Some(tensile) = m.tensile_pa {
                let tm = b
                    .instruments
                    .get(TENSILE_METER)
                    .ok_or_else(|| refusal("instrument"))?;
                measurements.push(measure(
                    tensile,
                    Unit::Pascal,
                    id,
                    TENSILE_METER,
                    t_at,
                    tm,
                    rng,
                )?);
            }
            if let Some(res) = m.surface_resistivity_ohm {
                let em = b
                    .instruments
                    .get(ELECTROMETER)
                    .ok_or_else(|| refusal("instrument"))?;
                measurements.push(measure(res, Unit::Ohm, id, ELECTROMETER, t_at, em, rng)?);
            }
            // Note (Q5): pure unfilled Bakelite C density is `None` -> NO measurement emitted!
            if let Some(rho_g_cm3) = m.density_g_cm3 {
                let dm = b
                    .instruments
                    .get(DENSITY_METER)
                    .ok_or_else(|| refusal("instrument"))?;
                measurements.push(measure(
                    rho_g_cm3 * 1000.0,
                    Unit::KilogramPerCubicMetre,
                    id,
                    DENSITY_METER,
                    t_at,
                    dm,
                    rng,
                )?);
            }
            observations.push(obs(id, "measure", state, None, m.density_g_cm3.is_some()));
        }
        Operation::ObserveResin { lot: id } => {
            let l = lot(b, id)?;
            let state = view::classify_lot(l, &t).map_err(resin_err)?;
            duration_s = s.time.observe_s;
            observations.push(obs(id, "look", state, None, false));
        }
        _ => return Err(LabError::Invalid("not a resin bench operation".into())),
    }

    Ok(Plan {
        next: pb.next,
        duration_s,
        measurements,
        observations,
        evaluation: ResinEvaluation {
            operation: format!("{op:?}")
                .split('{')
                .next()
                .unwrap_or("resin")
                .trim()
                .into(),
            materials: pb.materials,
            fed_reagent_elements: pb.fed_reagent_elements,
        },
    })
}

pub fn operation_seconds(_bench: &Bench, op: &Operation) -> Option<f64> {
    let s = settings().ok()?;
    Some(match op {
        Operation::PourResin { .. } => s.time.pour_s,
        Operation::WeighResin { .. } => s.time.weigh_s,
        Operation::DistillWoodResin { .. } => s.time.distill_wood_s,
        Operation::OxidizeMethanolResin { .. } => s.time.oxidize_methanol_s,
        Operation::MakeHexaResin { .. } => s.time.make_hexa_s,
        Operation::ExtractTarPhenolResin { .. } | Operation::AcidifyPhenoxideResin { .. } => {
            s.time.extract_phenol_s
        }
        Operation::SynthesizePhenolResin { .. } => s.time.synthetic_phenol_step_s * 5.0,
        Operation::CondensePhenolicResin { .. } => s.time.condense_resin_s,
        Operation::CompoundPhenolicResin { .. } => s.time.compound_s,
        Operation::CurePhenolicResin { minutes, .. } => s.time.cure_setup_s + minutes * 60.0,
        Operation::CoagulateMilkResin { .. } => s.time.coagulate_milk_s,
        Operation::HardenCaseinResin { days, .. } => days * 86_400.0,
        Operation::TestResinSolvent { .. } => s.time.test_solvent_s,
        Operation::TestResinHeat { .. } => s.time.test_heat_s,
        Operation::MeasureResinPiece { .. } => {
            s.time.test_water_s + s.time.test_mechanical_s + s.time.test_dielectric_s
        }
        Operation::ObserveResin { .. } => s.time.observe_s,
        _ => return None,
    })
}

impl Lab {
    /// POLY1c apparatus: resin & wood-distillation bench.
    pub fn new_resin(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new(bench, seed)?;
        lab.resin_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-16-resin".into();
        lab.manifest.models.push(data_fingerprint());
        lab.manifest.models.push(MODEL_TAG.into());
        Ok(lab)
    }

    pub(crate) fn apply_resin(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.resin_mode {
            return Err(LabError::Invalid(
                "use Lab::new_resin for the resin bench".into(),
            ));
        }
        let mut p = plan(b, op, rng)?;
        p.next.elapsed_s += p.duration_s;
        *b = p.next;
        r.time_s = p.duration_s;
        r.measurements.extend(p.measurements);
        r.observations.extend(p.observations);
        r.warnings
            .push(crate::Warning::Resin(Box::new(p.evaluation)));
        Ok(())
    }
}
