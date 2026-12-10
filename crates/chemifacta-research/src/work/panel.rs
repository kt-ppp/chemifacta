//! RT1b-2: research work done through a tool panel (ammonia recovery,
//! pre-heater and lime, sulfuric acid). The panel computes its action at the
//! request (its apparatus is built fresh from the player's conditions, so the
//! result does not depend on any later state); the result stays hidden in
//! the job and is handed back to the panel when the job has physically
//! finished. Durations and materials come from the experiment records the
//! action added, with the same work model as the bench.
use chemifacta_lab::{
    Bench, ExperimentRecord, Lab, ModelManifest, Operation, RecordedStep, StepResult, Warning,
    high_pressure::HighPressureEvaluation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Materials, Result, error, materials, time};
use crate::{NotebookRecord, require};

/// Panels whose sessions can be deferred (their export JSON is opaque here).
pub const PANELS: [&str; 37] = [
    "recovery",
    "preheater",
    "sulfuric",
    "metallurgy",
    "ceramics",
    "fertilizer",
    "soap",
    "elec",
    "organic",
    "chlor-alkali",
    "copper-refining",
    "copper-wet",
    "copper-fire",
    "dyeing",
    "high-pressure",
    "rubber",
    "resin",
    "cellulose",
    "fermentation",
    "pharma",
    "food",
    "nitric",
    "petroleum",
    "coal-gas",
    "air-separation",
    "coke-oven-gas",
    // ADV1S: the field-j benches.
    "lead-acid",
    "dry-cell",
    "nickel",
    "photo",
    "silicon",
    "aluminium",
    "radiation",
    // ELEC4-5S.
    "pot-materials",
    // ADV1f-4.
    "cuprous",
    // FERM3: glue and gelatin, starch and preserving.
    "provisions",
    // RES3b: the water analysis bench (analysis work, no lab bench).
    "water",
];
/// Largest panel export kept in a job (the panels' own save limit).
pub const MAXIMUM_PANEL_BYTES: usize = 8 * 1024 * 1024;

/// The panel's state after the first `operations` new operations of the job.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub operations: usize,
    pub after: String,
}

/// RES3b: what an analysis of a water sample is as research work. It has no
/// lab operations: the water bench works the analysis out when it is
/// requested (the readings are drawn from the seed of the lot, the method and
/// the number of the analysis), and the job holds them, unseen, as the one
/// checkpoint's `after` until the analysis is done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisPlan {
    /// Seconds of the analysis itself (evaporating, boiling, standing); the
    /// preparing and putting away are the work model's.
    pub seconds: f64,
    /// What it uses: `reagent:<formula>` in mol, `raw:fuel` in kg.
    pub materials: Materials,
    /// The notebook record written when the analysis is done (the result is
    /// in it, so it stays in the job until then).
    pub record: NotebookRecord,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelWork {
    pub panel: String,
    /// The panel's export when the work was requested (it is shown until the
    /// result arrives, and must still be the panel's state then).
    pub before: String,
    /// Boundaries where the work can stop; the last is the whole work.
    pub checkpoints: Vec<Checkpoint>,
    /// The action's key (e.g. `distill`), for the work's name.
    #[serde(default)]
    pub action: String,
    /// RES3b: an analysis of a water sample (`panel` is `water`; there is one
    /// checkpoint of one operation whose `after` is the hidden result).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<AnalysisPlan>,
}

/// FIX5: the other bench of a transfer. It takes in the lot the panel work
/// hands over, so the two panels change together or not at all.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub panel: String,
    /// Its export when the work was requested.
    pub before: String,
    /// Its export once the lot has arrived.
    pub after: String,
}

/// The other bench's side of a [`Delivery`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeerDelivery {
    pub panel: String,
    pub before: String,
    /// `None`: the lot never left (the panel stays as it was).
    pub after: Option<String>,
}

/// Work that hands a lot over is one hand-over with a peer that receives that
/// very lot (the same amounts and composition), and no other work has a peer.
pub(super) fn check_transfer(panel: &str, steps: &[NewStep], peer: Option<&Peer>) -> Result<()> {
    let hands_over = steps
        .iter()
        .any(|s| matches!(s.step.operation, Operation::HandOverLot { .. }));
    let Some(peer) = peer else {
        return require(!hands_over, "a lot handed over to no bench");
    };
    require(
        PANELS.contains(&peer.panel.as_str())
            && peer.panel != panel
            && peer.before.len() <= MAXIMUM_PANEL_BYTES
            && peer.after.len() <= MAXIMUM_PANEL_BYTES,
        "transfer peer",
    )?;
    let received = new_steps(&peer.before, &peer.after)?;
    let sent = match steps {
        [s] => match &s.step.operation {
            Operation::HandOverLot { from } => s.before.lots.get(from),
            _ => None,
        },
        _ => None,
    };
    let arrived = match &received[..] {
        [r] => match &r.step.operation {
            Operation::ReceiveLot { lot, .. } => Some(lot),
            _ => None,
        },
        _ => None,
    };
    require(sent.is_some() && sent == arrived, "transfer of another lot")
}

/// A finished (or stopped) panel job's result waiting to be handed back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub job: crate::work::JobId,
    pub panel: String,
    pub before: String,
    /// `None`: stopped before anything was done (the panel stays as it was).
    pub after: Option<String>,
    pub completed_day: u64,
    pub cancelled: bool,
    /// FIX5: handed back together with the panel's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer: Option<PeerDelivery>,
}

/// One operation the action added.
pub(super) struct NewStep {
    /// NOTE2c: the sample it read, from the experiment's whole history.
    pub sample: Option<crate::verification::SampleLineage>,
    pub before: Bench,
    pub after: Bench,
    pub step: RecordedStep,
    pub manifest: ModelManifest,
    /// Index of the record it belongs to (in order of appearance).
    pub record: usize,
}

fn records(value: &Value, out: &mut Vec<ExperimentRecord>) -> Result<()> {
    match value {
        Value::Object(map) => {
            let keys = ["initial", "seed", "manifest", "steps", "final_state"];
            if map.len() == keys.len() && keys.iter().all(|k| map.contains_key(*k)) {
                out.push(serde_json::from_value(value.clone()).map_err(error)?);
                return Ok(());
            }
            for v in map.values() {
                records(v, out)?;
            }
        }
        Value::Array(items) => {
            for v in items {
                records(v, out)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn parse(json: &str) -> Result<Vec<ExperimentRecord>> {
    require(json.len() <= MAXIMUM_PANEL_BYTES, "panel export too large")?;
    let value: Value = serde_json::from_str(json).map_err(error)?;
    let mut out = Vec::new();
    records(&value, &mut out)?;
    Ok(out)
}

/// The operations in `after` that are not in `before`, in order, each with
/// the bench before and after it (re-executed and compared step by step).
pub(super) fn new_steps(before: &str, after: &str) -> Result<Vec<NewStep>> {
    let old = parse(before)?;
    let new = parse(after)?;
    let mut steps = Vec::new();
    for (index, record) in new.iter().enumerate() {
        let from = old
            .iter()
            .filter(|o| {
                o.seed == record.seed
                    && o.initial == record.initial
                    && o.manifest == record.manifest
                    && o.steps.len() <= record.steps.len()
                    && o.steps[..] == record.steps[..o.steps.len()]
            })
            .map(|o| o.steps.len())
            .max()
            .unwrap_or(0);
        if from == record.steps.len() {
            continue;
        }
        let mut lab = Lab::replay_prefix(record, from).map_err(error)?;
        let history = crate::record::player_steps(&record.steps);
        let mut lineage = crate::verification::record_lineage(record.seed, &history, from)?;
        for (offset, step) in record.steps[from..].iter().enumerate() {
            let before = lab.state().clone();
            let result = lab.execute(step.operation.clone()).map_err(error)?;
            require(result == step.result, "panel record does not replay")?;
            steps.push(NewStep {
                sample: lineage.steps.remove(&offset),
                before,
                after: lab.state().clone(),
                step: step.clone(),
                manifest: lab.manifest().clone(),
                record: index,
            });
        }
    }
    Ok(steps)
}

impl PanelWork {
    pub(super) fn validate(&self) -> Result<()> {
        if let Some(a) = &self.analysis {
            return require(
                self.panel == "water"
                    && !self.action.is_empty()
                    && self.action.len() <= 32
                    && self
                        .action
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '_')
                    && self.before.is_empty()
                    && self.checkpoints.len() == 1
                    && self.checkpoints[0].operations == 1
                    && self.checkpoints[0].after.len() <= 4096
                    && a.seconds.is_finite()
                    && a.seconds > 0.0
                    && a.seconds <= time::MAXIMUM_SECONDS
                    && a.materials.len() <= 8
                    && a.materials.iter().all(|(k, v)| {
                        (k.starts_with("reagent:") || k.starts_with("raw:"))
                            && v.is_finite()
                            && *v > 0.0
                            && *v <= 1e6
                    })
                    && a.record.validate().is_ok(),
                "analysis work",
            );
        }
        require(
            PANELS.contains(&self.panel.as_str())
                && self.action.len() <= 32
                && self
                    .action
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_')
                && self.before.len() <= MAXIMUM_PANEL_BYTES
                && !self.checkpoints.is_empty()
                && self.checkpoints.len() <= 64
                && self
                    .checkpoints
                    .windows(2)
                    .all(|w| w[0].operations < w[1].operations)
                && self.checkpoints[0].operations > 0
                && self
                    .checkpoints
                    .iter()
                    .all(|c| c.after.len() <= MAXIMUM_PANEL_BYTES),
            "panel work",
        )
    }
    /// Every new operation of the whole work (the last checkpoint), checking
    /// that each checkpoint is the stated prefix.
    pub(super) fn steps(&self) -> Result<Vec<NewStep>> {
        self.validate()?;
        if self.analysis.is_some() {
            return Ok(Vec::new());
        }
        let last = self.checkpoints.last().ok_or_else(|| error("panel work"))?;
        let steps = new_steps(&self.before, &last.after)?;
        require(
            steps.len() == last.operations && steps.len() <= 5000,
            "panel checkpoint count",
        )?;
        for c in &self.checkpoints[..self.checkpoints.len() - 1] {
            require(
                new_steps(&self.before, &c.after)?.len() == c.operations,
                "panel checkpoint count",
            )?;
        }
        Ok(steps)
    }
    /// The checkpoint reached after `operations` operations (`None`: none).
    pub(super) fn reached(&self, operations: usize) -> Option<&Checkpoint> {
        self.checkpoints
            .iter()
            .rev()
            .find(|c| c.operations <= operations)
    }
}

/// Times and materials of the first `prefix` new steps (all of them: the
/// whole work).
pub(super) fn plan_steps(
    steps: &[NewStep],
    config: &super::WorkConfig,
) -> Result<(Vec<time::OperationTime>, Materials2)> {
    let mut parts = Vec::with_capacity(steps.len());
    for s in steps {
        parts.push(time::operation_time(
            &s.step.operation,
            &s.before,
            &s.manifest,
            &s.step.result,
            &config.time,
        )?);
    }
    Ok((parts, usage(steps, steps.len(), config)?))
}

pub(super) type Materials2 = (materials::Materials, materials::Materials, bool);

/// (all materials, known-only materials, some heat hidden) of the first
/// `prefix` steps.
pub(super) fn usage(
    steps: &[NewStep],
    prefix: usize,
    config: &super::WorkConfig,
) -> Result<Materials2> {
    let steps = &steps[..prefix.min(steps.len())];
    let mut groups: Vec<(usize, Vec<Bench>, Vec<RecordedStep>, Bench)> = Vec::new();
    for s in steps {
        match groups.last_mut() {
            Some(g) if g.0 == s.record => {
                g.1.push(s.after.clone());
                g.2.push(s.step.clone());
            }
            _ => groups.push((
                s.record,
                vec![s.after.clone()],
                vec![s.step.clone()],
                s.before.clone(),
            )),
        }
    }
    let runs: Vec<_> = groups
        .iter()
        .map(|(_, stages, recorded, before)| materials::Run {
            before,
            stages,
            steps: recorded,
        })
        .collect();
    let all = materials::usage(&runs, &config.materials)?;
    let (known, hidden) = materials::known_usage(&runs, &config.materials)?;
    Ok((all, known, hidden))
}

/// The checkpoints of panel work from the panel's export before the work and
/// after each stage of it (in order; the last is the whole work).
pub fn checkpoints(before: &str, afters: Vec<String>) -> Result<Vec<Checkpoint>> {
    require(
        !afters.is_empty() && afters.len() <= 64,
        "panel checkpoints",
    )?;
    afters
        .into_iter()
        .map(|after| {
            Ok(Checkpoint {
                operations: new_steps(before, &after)?.len(),
                after,
            })
        })
        .collect()
}

/// MET1c: the stored method of a metallurgy record from its operations: the
/// crucible furnace or retort run it contains, else the iron assay; `None`
/// (the work's name) for weighing only or a self-heated furnace.
pub(super) fn record_method(panel: &str, ops: &[&Operation], details: &[String]) -> Option<String> {
    // FIX5: the same method whichever bench the lot leaves.
    if ops
        .iter()
        .any(|op| matches!(op, Operation::HandOverLot { .. }))
    {
        return Some(crate::saved::BENCH_TRANSFER.to_owned());
    }
    if panel == "chlor-alkali" {
        return salt_method(ops, details.first().map(String::as_str));
    }
    if panel == "copper-refining" {
        return copper_refining_method(ops);
    }
    if panel == "lead-acid" {
        return accumulator_method(ops);
    }
    if panel == "dry-cell" {
        return dry_cell_method(ops);
    }
    if panel == "nickel" {
        return nickel_method(ops);
    }
    if panel == "aluminium" {
        return smelter_method(ops);
    }
    if panel == "bayer" {
        return bayer_method(ops);
    }
    if panel == "pot-materials" {
        return pot_materials_method(ops);
    }
    if panel == "radiation" {
        return radiation_method(ops);
    }
    if panel == "photo" {
        return photo_method(ops);
    }
    if panel == "silicon" {
        return silicon_method(ops);
    }
    if panel == "cuprous" {
        return cuprous_method(ops);
    }
    if panel == "provisions" {
        return provisions_method(ops);
    }
    if panel == "copper-wet" {
        return copper_wet_method(ops);
    }
    if panel == "copper-fire" {
        return copper_fire_method(ops);
    }
    if panel == "high-pressure" {
        return high_pressure_method(ops, details);
    }
    if panel == "coal-gas" {
        return coal_gas_method(ops, details);
    }
    if panel == "air-separation" {
        return air_separation_method(ops);
    }
    if panel == "coke-oven-gas" {
        return coke_oven_method(ops);
    }
    if panel == "rubber" {
        return rubber_method(ops);
    }
    if panel == "resin" {
        return resin_method(ops);
    }
    if panel == "fermentation" {
        return ferm_method(ops);
    }
    if panel == "pharma" || panel == "food" {
        return None;
    }
    if panel == "cellulose" {
        return cellulose_method(ops);
    }
    if panel == "nitric" {
        return nitric_method(ops, details);
    }
    if panel == "petroleum" {
        return petroleum_method(ops);
    }
    if panel == "dyeing" {
        return dyeing_method(ops, details);
    }
    if panel == "ceramics" {
        return ceramics_method(ops);
    }
    if panel == "fertilizer" {
        return fertilizer_method(ops);
    }
    if panel == "soap" {
        return soap_method(ops);
    }
    if panel == "elec" {
        return elec_method(ops);
    }
    if panel == "organic" {
        return organic_method(ops);
    }
    if panel != "metallurgy" {
        return None;
    }
    for op in ops {
        match op {
            Operation::FireCrucible { settings, .. } => {
                use chemifacta_lab::metallurgy::{FurnaceAtmosphere, FurnaceHeating};
                let FurnaceHeating::Temperature { kelvin } = settings.heating else {
                    return None;
                };
                return Some(crate::saved::metallurgy_crucible(
                    kelvin - 273.15,
                    settings.atmosphere == FurnaceAtmosphere::Charcoal,
                    settings.hold_s / 60.0,
                ));
            }
            Operation::CarbonizeInRetort { settings, .. } => {
                return Some(crate::saved::metallurgy_retort(
                    settings.final_temperature_k - 273.15,
                    settings.heating_rate_k_per_min,
                ));
            }
            _ => {}
        }
    }
    ops.iter()
        .any(|op| {
            matches!(
                op,
                Operation::DigestInAcid { .. }
                    | Operation::Filter { .. }
                    | Operation::FilterWet { .. }
                    | Operation::Transfer { .. }
                    | Operation::WashCrystals { .. }
                    | Operation::IgnitePrecipitate { .. }
                    | Operation::Measure { .. }
                    | Operation::CalculateIronFraction { .. }
            )
        })
        .then(|| crate::saved::METALLURGY_ASSAY.to_owned())
}

/// CER1c: the stored method of a ceramics record: its first melt, forming,
/// annealing, burn, slaking, moulding, curing (of some days) or strength
/// test; `None` (the work's name) for weighing, cooling in the air or
/// looking only.
fn ceramics_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::glass::model::Cooling;
    use chemifacta_core::lime::{calcine::Ventilation, mortar::Shape};
    const C: f64 = 273.15;
    ops.iter().find_map(|op| match op {
        Operation::MeltBatch { settings, .. } => Some(saved::glass_melt(
            settings.temperature_k - C,
            settings.hold_s / 60.0,
        )),
        Operation::FormGlass { temperature_k, .. } => Some(saved::glass_form(temperature_k - C)),
        Operation::AnnealGlass {
            cooling: Cooling::Annealed { hold_k, hold_s },
            ..
        } => Some(saved::glass_anneal(hold_k - C, hold_s / 60.0)),
        Operation::CalcineLot { settings, .. } => Some(saved::lime_calcine(
            settings.temperature_k - C,
            settings.hold_s / 60.0,
            settings.ventilation == Ventilation::Covered,
        )),
        Operation::SlakeLime { .. } => Some(saved::LIME_SLAKE.to_owned()),
        Operation::MouldSpecimens { shape, count, .. } => Some(saved::lime_mould(
            match shape {
                Shape::Briquette => "briquette",
                Shape::Prism { .. } => "prism",
                Shape::Cylinder { .. } => "cylinder",
                Shape::Slab { faces: 1, .. } => "slab_one",
                Shape::Slab { .. } => "slab_two",
            },
            *count,
        )),
        Operation::CureSpecimens { curing, days, .. } if *days > 0.0 => {
            use chemifacta_core::lime::mortar::Curing;
            Some(saved::lime_cure(
                match curing {
                    Curing::Air { .. } => "air",
                    Curing::Moist => "moist",
                    Curing::Sealed => "sealed",
                    Curing::Water => "water",
                },
                *days,
            ))
        }
        Operation::TestStrength { mode, .. } => Some(saved::lime_test(match mode {
            chemifacta_core::lime::strength::StrengthMode::Tension => "tension",
            chemifacta_core::lime::strength::StrengthMode::Compression => "compression",
        })),
        // GEO1d-3b: the porcelain bench's firing, glaze firing and absorption test.
        Operation::FireBody { settings, .. } => Some(saved::porcelain_fire(
            settings.temperature_k - C,
            settings.hold_s / 60.0,
        )),
        Operation::GlazePiece { settings, .. } => Some(saved::porcelain_glaze(
            settings.temperature_k - C,
            settings.hold_s / 60.0,
        )),
        Operation::TestAbsorption { .. } => Some(saved::PORCELAIN_ABSORPTION.to_owned()),
        _ => None,
    })
}

/// ACID2c: the stored method of an acids and fertilizer record: its first HCl
/// generation, HCl absorption, superphosphate mixing, curing (of some days),
/// ammonium sulfate crystallization, phosphorus gravimetric assay or acid
/// titration; `None` (the work's name) for weighing, looking or mixing mother
/// liquor only.
fn fertilizer_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::fertilizer::analysis::ExtractionMode;
    const C: f64 = 273.15;
    ops.iter().find_map(|op| match op {
        Operation::GenerateHclGas { settings, .. } => {
            Some(saved::fertilizer_hcl_generate(settings.temperature_k - C))
        }
        Operation::AbsorbHclGas { .. } => Some(saved::FERTILIZER_HCL_ABSORB.to_owned()),
        Operation::MixSuperphosphate { .. } => Some(saved::FERTILIZER_SSP_MIX.to_owned()),
        Operation::CureSuperphosphate { days, .. } if *days > 0.0 => {
            Some(saved::fertilizer_ssp_cure(*days))
        }
        Operation::CrystallizeAmmoniumSulfate { .. } => {
            Some(saved::FERTILIZER_AMMONIUM_SULFATE.to_owned())
        }
        Operation::ExtractPhosphorus { mode, .. } => {
            Some(saved::fertilizer_phosphorus_assay(match mode {
                ExtractionMode::Water => "water",
                ExtractionMode::Citrate => "citrate",
                ExtractionMode::AcidDigestion { .. } => "acid",
            }))
        }
        Operation::TitrateFertilizerAcid { .. } => Some(saved::FERTILIZER_TITRATION.to_owned()),
        Operation::AssayAmmonia { .. } => Some(saved::FERTILIZER_AMMONIA_ASSAY.to_owned()),
        _ => None,
    })
}

/// FAT1c: the stored method of a soap record: its first causticizing,
/// saponification, salting out, Clark's hardness test or titration; `None`
/// (the work's name) for weighing, taking out or looking only.
fn soap_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::soap::analysis::Method;
    const C: f64 = 273.15;
    ops.iter().find_map(|op| match op {
        Operation::CausticizeLye { settings, .. } => Some(saved::soap_causticize(
            settings.temperature_k - C,
            settings.stir_s / 60.0,
        )),
        Operation::SaponifyKettle { settings, .. } => Some(saved::soap_saponify(
            settings.temperature_k - C,
            settings.hold_s / 60.0,
        )),
        Operation::SaltOutSoap { salt_kg, .. } => Some(saved::soap_salt_out(*salt_kg * 1e3)),
        Operation::DoseSoapSolution { .. } => Some(saved::SOAP_HARDNESS.to_owned()),
        Operation::TitrateLot { method, .. } => Some(saved::soap_titrate(match method {
            Method::Saponification => "saponification",
            Method::Acid => "acid",
            Method::FreeAlkali => "free_alkali",
        })),
        _ => None,
    })
}

/// ELEC1c: the stored method of an electricity record: its first
/// open-circuit voltage, discharge, electrolysis (battery or power supply),
/// electrode weighing or gas volume; `None` (the work's name) for making a
/// liquid, assembling, calibrating, looking or taking apart only.
fn elec_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::MeasureOpenCircuitVoltage { .. } => Some(saved::ELEC_EMF.to_owned()),
        Operation::DischargeDaniellBattery { .. } => Some(saved::ELEC_DISCHARGE.to_owned()),
        Operation::ElectrolyzeWithBattery { .. } => Some(saved::elec_electrolysis("battery")),
        Operation::ElectrolyzeWithPowerSupply { .. } => Some(saved::elec_electrolysis("supply")),
        Operation::WeighElectroElectrode { .. } => Some(saved::ELEC_WEIGH.to_owned()),
        Operation::MeasureElectroGasVolume { .. } => Some(saved::ELEC_GAS_VOLUME.to_owned()),
        _ => None,
    })
}

/// ELEC3b: the stored method of a copper refining record: its first run, bath
/// analysis or solid analysis; `None` (the work's name) for making a bath,
/// assembling, weighing, looking or taking apart only.
fn copper_refining_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::RunRefiningCell { .. } => Some(saved::COPPER_REFINING.to_owned()),
        Operation::AssayRefiningBath { .. } => Some(saved::COPPER_BATH_ASSAY.to_owned()),
        Operation::AssayRefiningSolid { .. } => Some(saved::COPPER_SOLID_ASSAY.to_owned()),
        _ => None,
    })
}

/// ADV1b: the stored method of a lead-acid record: its first run (charge or discharge),
/// acid titration or hydrometer reading; `None` (the work's name) for making acid or plates,
/// assembling, weighing, looking or taking apart only.
fn accumulator_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::electro::lead_acid::Direction;
    ops.iter().find_map(|op| match op {
        Operation::RunAccumulator {
            direction: Direction::Charge,
            ..
        } => Some(saved::ACCUMULATOR_CHARGE.to_owned()),
        Operation::RunAccumulator {
            direction: Direction::Discharge,
            ..
        } => Some(saved::ACCUMULATOR_DISCHARGE.to_owned()),
        Operation::AssayAccumulatorAcid { .. } => Some(saved::ACCUMULATOR_ACID_ASSAY.to_owned()),
        Operation::ReadAccumulatorHydrometer { .. } => {
            Some(saved::ACCUMULATOR_HYDROMETER.to_owned())
        }
        _ => None,
    })
}

/// ADV1f: the stored method of a dry-cell record: its first discharge, rest on open circuit or
/// ore analysis; `None` (the work's name) for making the liquid, packing, weighing, looking or
/// taking apart only.
fn dry_cell_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::RunDryCell {
            load_ohm: Some(_), ..
        } => Some(saved::DRY_CELL_DISCHARGE.to_owned()),
        Operation::RunDryCell { load_ohm: None, .. } => Some(saved::DRY_CELL_REST.to_owned()),
        Operation::AssayManganeseOre { .. } => Some(saved::DRY_CELL_ORE_ASSAY.to_owned()),
        _ => None,
    })
}

/// ADV1f-2: the stored method of a nickel record: its first furnace step, hydroxide step, cell
/// run or analysis; `None` (the work's name) for filling, weighing, looking or taking apart only.
fn nickel_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::electro::nickel_iron::NickelIronDirection as Direction;
    ops.iter().find_map(|op| {
        let key = match op {
            Operation::RoastNickelOre { .. } => saved::NICKEL_ROAST,
            Operation::SmeltNickelMatte { .. } => saved::NICKEL_SMELT,
            Operation::RefineNickelMatte { .. } => saved::NICKEL_REFINE,
            Operation::DeadRoastNickelMatte { .. } => saved::NICKEL_DEAD_ROAST,
            Operation::ReduceNickelOxide { .. } => saved::NICKEL_REDUCE,
            Operation::DissolveNickelOxide { .. }
            | Operation::PrecipitateNickelHydroxide { .. } => saved::NICKEL_HYDROXIDE,
            Operation::RunNickelIronCell {
                direction: Direction::Charge,
                ..
            } => saved::NICKEL_IRON_CHARGE,
            Operation::RunNickelIronCell {
                direction: Direction::Discharge,
                ..
            } => saved::NICKEL_IRON_DISCHARGE,
            Operation::AssayNickelSample { .. } => saved::NICKEL_ASSAY,
            _ => return None,
        };
        Some(key.to_owned())
    })
}

/// ADV1c: the stored method of a photographic record: its first coating, exposure, bath (a bath
/// with ferrous salt is a developer, one with a ligand a fixing bath), density reading or mirror;
/// `None` (the work's name) for mixing, weighing or looking only.
fn photo_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::CoatPhotoSheet { .. } => Some(saved::PHOTO_COAT.to_owned()),
        Operation::ExposePhotoSheet { .. } => Some(saved::PHOTO_EXPOSE.to_owned()),
        Operation::ImmersePhotoSheet { bath, .. }
            if bath.contains("fix") || bath.contains("thiosulfate") =>
        {
            Some(saved::PHOTO_FIX.to_owned())
        }
        // Washing in water is neither: the work's name.
        Operation::ImmersePhotoSheet { bath, .. } if bath.ends_with("-water") => None,
        Operation::ImmersePhotoSheet { .. } => Some(saved::PHOTO_DEVELOP.to_owned()),
        Operation::ReadPhotoDensity { .. } => Some(saved::PHOTO_DENSITY.to_owned()),
        Operation::MakeSilverMirror { .. } | Operation::ReadMirror { .. } => {
            Some(saved::SILVER_MIRROR.to_owned())
        }
        Operation::RecoverSilverWithIron { .. } => Some(saved::SILVER_RECOVERY.to_owned()),
        // ADV1f-3 (the dry-plate bench shares the photographic panel).
        Operation::StripBromine { .. } => Some(saved::BROMINE_STRIP.to_owned()),
        Operation::MakePotassiumBromide { .. } => Some(saved::POTASSIUM_BROMIDE.to_owned()),
        Operation::AssayBromideSalt { .. } => Some(saved::BROMIDE_ASSAY.to_owned()),
        Operation::MakeEmulsion { .. } => Some(saved::EMULSION_MAKE.to_owned()),
        Operation::RipenEmulsion { .. } => Some(saved::EMULSION_RIPEN.to_owned()),
        Operation::WashEmulsion { .. } => Some(saved::EMULSION_WASH.to_owned()),
        Operation::CoatDryPlate { .. } => Some(saved::DRY_PLATE_COAT.to_owned()),
        _ => None,
    })
}

/// ADV1f-4: the stored method of a cuprous oxide record: its first making or testing step;
/// `None` (the work's name) for weighing or looking only.
fn cuprous_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::OxidizeCopperPlate { .. } => Some(saved::COPPER_PLATE_OXIDATION.to_owned()),
        Operation::PolishCopperPlate { .. } => Some(saved::COPPER_PLATE_POLISH.to_owned()),
        Operation::ReduceCopperSolution { .. } => Some(saved::COPPER_SUGAR_REDUCTION.to_owned()),
        Operation::FilterCopperPrecipitate { .. } => Some(saved::COPPER_FILTRATION.to_owned()),
        Operation::TestCopperPowder { .. } => Some(saved::COPPER_TUBE_TEST.to_owned()),
        Operation::ReduceCopperInHydrogen { .. } => Some(saved::COPPER_HYDROGEN_ASSAY.to_owned()),
        _ => None,
    })
}

/// FERM3: the stored method of a provisions record: its first working step; `None` (the work's
/// name) for blending, packing or looking only.
fn provisions_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_lab::provisions::ProvisionStep as S;
    ops.iter().find_map(|op| {
        let Operation::Provision(step) = op else {
            return None;
        };
        let method = match step {
            S::Wash { .. } | S::Lime { .. } | S::Delime { .. } => saved::GLUE_STOCK_PREPARATION,
            S::Demineralise { .. } | S::PrecipitatePhosphate { .. } => saved::BONE_LEACHING,
            S::Boil { .. } => saved::GLUE_BOILING,
            S::Clarify { .. } | S::Evaporate { .. } | S::DryGelatin { .. } => saved::GLUE_FINISHING,
            S::Rasp { .. } | S::Settle { .. } | S::DryStarch { .. } => saved::STARCH_WASHING,
            S::Cure { .. } => saved::FOOD_CURING,
            S::Examine { .. } => saved::PROVISION_TEST,
            S::Blend { .. } | S::PackPhotographic { .. } => return None,
        };
        Some(method.to_owned())
    })
}

/// ELEC4b: the stored method of an aluminium record: its first run, heating or bath assay;
/// `None` (the work's name) for mixing, assembling, feeding, tapping, sampling, weighing or
/// looking only.
fn smelter_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::RunSmelter { .. } => Some(saved::SMELTER_RUN.to_owned()),
        Operation::HeatSmelter { .. } => Some(saved::SMELTER_HEATING.to_owned()),
        Operation::AssaySmelterBath { .. } => Some(saved::SMELTER_BATH_ASSAY.to_owned()),
        _ => None,
    })
}

/// NUC1S: the stored method of a radiation record: its first count of a
/// sample, separation, half-life fit or background count; `None` (the work's
/// name) for setting up, receiving or waiting only.
fn radiation_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::MeasureNuclearSample { .. } => Some(saved::NUCLEAR_MEASURE.to_owned()),
        Operation::SeparateNuclearSample { .. } => Some(saved::NUCLEAR_SEPARATE.to_owned()),
        Operation::FitNuclearHalfLife { .. } => Some(saved::NUCLEAR_FIT.to_owned()),
        Operation::MeasureNuclearBackground { .. } => Some(saved::NUCLEAR_BACKGROUND.to_owned()),
        _ => None,
    })
}

/// ELEC4d: the stored method of a Bayer record: its first digestion, precipitation,
/// calcination or assay; `None` (the work's name) for mixing, washing, weighing or looking only.
fn bayer_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::DigestBauxite { .. } => Some(saved::BAYER_DIGESTION.to_owned()),
        Operation::PrecipitateHydrate { .. } => Some(saved::BAYER_PRECIPITATION.to_owned()),
        Operation::CalcineHydrate { .. } => Some(saved::BAYER_CALCINATION.to_owned()),
        Operation::AssayBayerSolid { .. } | Operation::AssayBayerLiquor { .. } => {
            Some(saved::BAYER_ASSAY.to_owned())
        }
        _ => None,
    })
}

/// ELEC4e: the stored method of an anode-and-fluoride record: its first synthesis, firing or
/// assay; `None` (the work's name) for kneading, weighing or looking only.
fn pot_materials_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| {
        let method = match op {
            Operation::CalcineCoke { .. } => saved::ANODE_CALCINATION,
            Operation::BakeAnode { .. } => saved::ANODE_BAKING,
            Operation::AssayAnodeCarbon { .. } => saved::ANODE_ASSAY,
            Operation::MakeHydrofluoricAcid { .. } => saved::HYDROFLUORIC_ACID,
            Operation::PrecipitateCryolite { .. } => saved::CRYOLITE_SYNTHESIS,
            Operation::FluorinateAlumina { .. } => saved::ALUMINIUM_FLUORIDE_SYNTHESIS,
            Operation::AssayFluorideSolid { .. } | Operation::AssayHydrofluoricAcid { .. } => {
                saved::FLUORIDE_ASSAY
            }
            _ => return None,
        };
        Some(method.to_owned())
    })
}

/// ADV1d: the stored method of a silicon-bench record: its first furnace run, assay, chlorination, rectification or
/// analysis; `None` (the work's name) for looking only.
fn silicon_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::RunElectricFurnace { .. } => Some(saved::SILICON_FURNACE.to_owned()),
        Operation::AssaySilicon { .. } => Some(saved::SILICON_ASSAY.to_owned()),
        Operation::ChlorinateSilicon { .. } => Some(saved::SILICON_CHLORINATION.to_owned()),
        Operation::RectifyChlorosilane { .. } => Some(saved::SILICON_RECTIFICATION.to_owned()),
        Operation::AnalyseChlorosilane { .. } => Some(saved::SILICON_ANALYSIS.to_owned()),
        _ => None,
    })
}

/// MET2a: the stored method of a wet copper record: its first run, liquor
/// analysis or solid analysis; `None` (the work's name) for charging, adding,
/// separating, weighing or looking only.
fn copper_wet_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::RunWetCopperTank { .. } => Some(saved::WET_COPPER_RUN.to_owned()),
        Operation::AssayWetCopperLiquor { .. } => Some(saved::WET_COPPER_LIQUOR_ASSAY.to_owned()),
        Operation::AssayWetCopperSolid { .. } => Some(saved::WET_COPPER_SOLID_ASSAY.to_owned()),
        _ => None,
    })
}

/// MET2b: the stored method of a fire-refining record: its first blow, poling
/// or sample analysis; `None` (the work's name) for charging, adding, skimming,
/// sampling, casting, weighing or looking only.
fn copper_fire_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::BlowCopperHearth { .. } => Some(saved::COPPER_FIRE_BLOW.to_owned()),
        Operation::PoleCopperHearth { .. } => Some(saved::COPPER_FIRE_POLE.to_owned()),
        Operation::AssayCopperSample { .. } => Some(saved::COPPER_FIRE_SAMPLE_ASSAY.to_owned()),
        _ => None,
    })
}

/// ELEC2c: the stored method of a salt cell record: its first run (named by
/// the anode of the cell it passed current through), gas analysis, catholyte
/// titration, chlorine absorption or available chlorine; `None` (the work's
/// name) for making brine, assembling, weighing, looking or taking apart
/// only.
fn salt_method(ops: &[&Operation], anode: Option<&str>) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| match op {
        Operation::RunDiaphragmCell { .. } => anode.map(saved::salt_electrolysis),
        Operation::AnalyseCellGas { .. } => Some(saved::SALT_GAS.to_owned()),
        Operation::TitrateCatholyte { .. } => Some(saved::SALT_CATHOLYTE.to_owned()),
        Operation::AbsorbChlorine { .. } => Some(saved::SALT_BLEACH.to_owned()),
        Operation::AssayAvailableChlorine { .. } => Some(saved::SALT_CHLORINE.to_owned()),
        _ => None,
    })
}

/// HP1c: the stored method of a high-pressure record: its first synthesis
/// run (named by the cylinder's pressure and the bed temperature; the work's
/// name when the runs differ), ammonia titration, water measurement or gas
/// analysis; `None` (the work's name) for preparing gases, weighing or
/// looking only.
fn high_pressure_method(ops: &[&Operation], details: &[String]) -> Option<String> {
    use crate::saved;
    let first = ops.iter().find(|op| {
        matches!(
            op,
            Operation::HpRunSynthesisTube { .. }
                | Operation::HpTitrateAmmonia { .. }
                | Operation::HpMeasureGasWater { .. }
                | Operation::HpAnalyseGas { .. }
        )
    })?;
    match first {
        Operation::HpRunSynthesisTube { .. } => {
            let run = details.first()?;
            if details.iter().any(|d| d != run) {
                return None;
            }
            let (atm, celsius) = run.split_once(',')?;
            Some(saved::hp_synthesis(atm, celsius))
        }
        Operation::HpTitrateAmmonia { .. } => Some(saved::HP_TITRATE.to_owned()),
        Operation::HpMeasureGasWater { .. } => Some(saved::HP_WATER.to_owned()),
        _ => Some(saved::HP_ANALYSE.to_owned()),
    }
}

/// HP1f-1.2: the stored method of a coal gas bench record: as the
/// high-pressure bench's where it ran the synthesis tube or an analysis
/// (carbon monoxide by iodine pentoxide named for itself), else its first
/// gas making or washing step; `None` (the work's name) for regenerating
/// liquor, mixing, compressing, drying, weighing or looking only.
fn coal_gas_method(ops: &[&Operation], details: &[String]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::high_pressure::coal_gas::Generator;
    let read = ops.iter().find(|op| {
        matches!(
            op,
            Operation::HpRunSynthesisTube { .. }
                | Operation::HpTitrateAmmonia { .. }
                | Operation::CoalAnalyseGas { .. }
                | Operation::CoalMeasureCarbonMonoxide { .. }
        )
    });
    match read {
        Some(Operation::CoalAnalyseGas { .. }) => return Some(saved::HP_ANALYSE.to_owned()),
        Some(Operation::CoalMeasureCarbonMonoxide { .. }) => {
            return Some(saved::COAL_MONOXIDE.to_owned());
        }
        Some(_) => return high_pressure_method(ops, details),
        None => {}
    }
    ops.iter().find_map(|op| match op {
        Operation::CoalRunGenerator { generator, .. } => {
            Some(saved::coal_generate(match generator {
                Generator::WaterGas => "water_gas",
                Generator::ProducerGas => "producer_gas",
            }))
        }
        Operation::CoalShiftGas { .. } => Some(saved::COAL_SHIFT.to_owned()),
        Operation::CoalScrubGas { .. } => Some(saved::COAL_SCRUB.to_owned()),
        Operation::CoalCopperWash { .. } => Some(saved::COAL_COPPER.to_owned()),
        _ => None,
    })
}

/// POLY1c-3: the stored method of a resin record: the cure's temperature or
/// the condensation's catalyst; `None` (the work's name) for the rest, also
/// when the record holds two different settings.
fn resin_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::resin::PfCatalyst;
    let mut condensed: Vec<PfCatalyst> = Vec::new();
    let mut cured: Vec<String> = Vec::new();
    for op in ops {
        match op {
            Operation::CondensePhenolicResin { catalyst, .. } => condensed.push(*catalyst),
            Operation::CurePhenolicResin { temperature_k, .. } => {
                cured.push(format!("{:.0}", temperature_k - 273.15));
            }
            _ => {}
        }
    }
    if let Some(first) = cured.first() {
        return cured
            .iter()
            .all(|c| c == first)
            .then(|| saved::resin_cure(first));
    }
    let first = condensed.first()?;
    condensed.iter().all(|c| c == first).then(|| {
        match first {
            PfCatalyst::Base => saved::RESIN_CONDENSE_AMMONIA,
            PfCatalyst::Acid => saved::RESIN_CONDENSE_ACID,
        }
        .to_owned()
    })
}

fn ferm_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::fermentation::{AceticStrain, Strain, view::Test};
    let mut strains: Vec<&'static str> = Vec::new();
    let mut saccharify: Vec<&'static str> = Vec::new();
    let mut pressed = false;
    let mut tests: Vec<&'static str> = Vec::new();
    for op in ops {
        match op {
            Operation::FermentAlcoholFerm { strain, .. } => strains.push(match strain {
                Strain::Brewing1 => "brewing_1",
                Strain::Brewing2Cold => "brewing_2_cold",
                Strain::WildMonosaccharide => "wild_monosaccharide",
            }),
            Operation::FermentAceticFerm { strain, .. } => strains.push(match strain {
                AceticStrain::SlowCask => "slow_cask",
                AceticStrain::FastTower => "fast_tower",
            }),
            Operation::MashMaltFerm { .. } => saccharify.push("malt"),
            Operation::CookAcidFerm { .. } => saccharify.push("acid"),
            Operation::PressJuiceFerm { .. } => pressed = true,
            Operation::TestFerm { test, .. } => match test {
                Test::Polarimeter { .. } => tests.push(saved::FERM_POLARIMETER),
                Test::Fehling { .. } => tests.push(saved::FERM_FEHLING),
                Test::Iodine => tests.push(saved::FERM_IODINE),
                Test::Gravity => tests.push(saved::FERM_BALLING),
                Test::TotalAcid | Test::VolatileAcid => tests.push(saved::FERM_ACID_TITRATE),
                Test::MethanolColour | Test::MethanolRefractometer => {
                    tests.push(saved::FERM_METHANOL_TEST)
                }
                Test::Barfoed | Test::MineralAcid => {}
            },
            _ => {}
        }
    }
    if let Some(&first) = strains.first() {
        return strains
            .iter()
            .all(|s| *s == first)
            .then(|| saved::ferm_ferment(first));
    }
    if let Some(&first) = saccharify.first() {
        return saccharify
            .iter()
            .all(|m| *m == first)
            .then(|| saved::ferm_saccharify(first));
    }
    if pressed {
        return Some(saved::FERM_JUICE.to_owned());
    }
    let first = tests.first()?;
    tests
        .iter()
        .all(|t| t == first)
        .then(|| (*first).to_owned())
}

/// POLY1d-3: the stored method of a cellulose bench record.
fn cellulose_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::cellulose::PulpMethod;
    for op in ops {
        match op {
            Operation::SpinViscoseRayonCellulose { .. } => {
                return Some(saved::CELLULOSE_SPIN_VISCOSE.to_owned());
            }
            Operation::SpinCuprammoniumCellulose { .. } => {
                return Some(saved::CELLULOSE_SPIN_CUPRA.to_owned());
            }
            Operation::CastCellophaneCellulose { .. } => {
                return Some(saved::CELLULOSE_CAST.to_owned());
            }
            _ => {}
        }
    }
    for op in ops {
        match op {
            Operation::SteepAgeCellulose { .. }
            | Operation::XanthateCellulose { .. }
            | Operation::DissolveRipenCellulose { .. } => {
                return Some(saved::CELLULOSE_VISCOSE.to_owned());
            }
            Operation::CookPulpCellulose { method, .. } => {
                return Some(
                    match method {
                        PulpMethod::Sulfite => saved::CELLULOSE_COOK_SULFITE,
                        PulpMethod::Soda => saved::CELLULOSE_COOK_SODA,
                    }
                    .to_owned(),
                );
            }
            _ => {}
        }
    }
    ops.iter()
        .any(|op| {
            matches!(
                op,
                Operation::MeasureCellulose { .. } | Operation::TestCelluloseIdentification { .. }
            )
        })
        .then(|| saved::CELLULOSE_TEST.to_owned())
}

/// HP1f-2.2: the stored method of an air separation bench record: the gas
/// analysis where it read one, else its first plant (named by its machine and
/// columns) or liquefaction (by its machine); `None` (the work's name) for
/// boiling liquid air off, weighing or looking only.
fn air_separation_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::high_pressure::air_separation::{Columns, Machine};
    let machine = |machine: &Machine| match machine {
        Machine::Linde => "linde",
        Machine::Claude => "claude",
    };
    if ops
        .iter()
        .any(|op| matches!(op, Operation::HpAnalyseGas { .. }))
    {
        return Some(saved::HP_ANALYSE.to_owned());
    }
    ops.iter().find_map(|op| match op {
        Operation::AirRunPlant {
            machine: m,
            columns,
            ..
        } => Some(saved::air_plant(
            machine(m),
            match columns {
                Columns::Single => "single",
                Columns::Double => "double",
            },
        )),
        Operation::AirLiquefy { machine: m, .. } => Some(saved::air_liquefy(machine(m))),
        _ => None,
    })
}

/// HP1f-2.2: the stored method of a coke-oven gas bench record: a gas
/// analysis where it read one (carbon monoxide by iodine pentoxide named for
/// itself), else its low-temperature separation; `None` (the work's name) for
/// the washes, drying, weighing or looking only.
fn coke_oven_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    if ops
        .iter()
        .any(|op| matches!(op, Operation::CoalMeasureCarbonMonoxide { .. }))
    {
        return Some(saved::COAL_MONOXIDE.to_owned());
    }
    if ops.iter().any(|op| {
        matches!(
            op,
            Operation::CoalAnalyseGas { .. } | Operation::HpAnalyseGas { .. }
        )
    }) {
        return Some(saved::HP_ANALYSE.to_owned());
    }
    ops.iter().find_map(|op| match op {
        Operation::CokeSeparate { .. } => Some(saved::COKE_SEPARATE.to_owned()),
        _ => None,
    })
}

/// POLY1b: the stored method of a rubber bench record: its first cure (named
/// by its temperature and minutes, as set; the work's name when its cures
/// differ), combined-sulphur determination or swelling or stretching trial;
/// `None` (the work's name) for coagulating, milling, pouring, weighing or
/// looking only.
fn rubber_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    let first = ops.iter().find(|op| {
        matches!(
            op,
            Operation::CureRubber { .. }
                | Operation::AssayCombinedSulphur { .. }
                | Operation::SwellRubber { .. }
                | Operation::StretchRubber { .. }
        )
    })?;
    match first {
        Operation::CureRubber { .. } => {
            let mut cures = ops.iter().filter_map(|op| match op {
                Operation::CureRubber {
                    temperature_k,
                    minutes,
                    ..
                } => Some((
                    format!("{:.0}", temperature_k - 273.15),
                    format!("{minutes:.0}"),
                )),
                _ => None,
            });
            let run = cures.next()?;
            if cures.any(|other| other != run) {
                return None;
            }
            Some(saved::rubber_cure(&run.0, &run.1))
        }
        Operation::AssayCombinedSulphur { .. } => Some(saved::RUBBER_ASSAY.to_owned()),
        _ => Some(saved::RUBBER_TRIAL.to_owned()),
    }
}

/// HP1e-3: the stored method of a nitric acid record: its first retort run
/// (named by the pot temperature as set), ammonia oxidation, titration (named
/// by the sample: nitric acid, sulfuric acid or nitre cake) or hydrometer
/// reading; `None` (the work's name) for the towers, pouring, weighing or
/// looking only.
fn nitric_method(ops: &[&Operation], details: &[String]) -> Option<String> {
    use crate::saved;
    let mut titrations = details.iter();
    ops.iter().find_map(|op| match op {
        Operation::NitricRetort {
            pot_temperature_k, ..
        } => Some(saved::nitric_retort(pot_temperature_k - 273.15)),
        Operation::NitricOxidizeAmmonia { .. } => Some(saved::NITRIC_OXIDATION.to_owned()),
        Operation::NitricTitrate { .. } => titrations.next().and_then(|d| {
            Some(
                match d.as_str() {
                    NITRIC_ACID_DETAIL => saved::NITRIC_TITRATE,
                    NITRIC_SULFURIC_DETAIL => saved::NITRIC_SULFURIC_TITRATE,
                    NITRIC_CAKE_DETAIL => saved::NITRIC_CAKE_TITRATE,
                    _ => return None,
                }
                .to_owned(),
            )
        }),
        Operation::NitricHydrometer { .. } => Some(saved::NITRIC_HYDROMETER.to_owned()),
        _ => None,
    })
}

const NITRIC_ACID_DETAIL: &str = "acid";
const NITRIC_SULFURIC_DETAIL: &str = "sulfuric";
const NITRIC_CAKE_DETAIL: &str = "cake";

/// PET1c-2: the stored method of a petroleum bench record: its first
/// distillation, retort run, acid wash, wax pressing, fire test or gravity;
/// `None` (the work's name) for pouring, weighing, soda washing, receiving or
/// looking only.
fn petroleum_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    ops.iter().find_map(|op| {
        let method = match op {
            Operation::DistillPetroleum { slow: true, .. } => saved::PETROLEUM_DISTILL_CRACKING,
            Operation::DistillPetroleum { .. } => saved::PETROLEUM_DISTILL,
            Operation::RetortShale { .. } => saved::PETROLEUM_RETORT,
            Operation::WashOilAcid { .. } => saved::PETROLEUM_ACID_WASH,
            Operation::PressParaffin { .. } => saved::PETROLEUM_PRESS,
            Operation::FireTestOil { .. } => saved::PETROLEUM_FIRE_TEST,
            Operation::MeasureOilGravity { .. } => saved::PETROLEUM_GRAVITY,
            _ => return None,
        };
        Some(method.to_owned())
    })
}

/// What a record's name needs from the bench around a step: the anode key
/// (`carbon`, `magnetite`) of the salt cell a run passed current through,
/// `fibre,mordant,dyestuff` of a dyed cloth, or `atm,celsius` of a
/// synthesis run (the cylinder's pressure and the bed temperature, both
/// shown to the player).
pub(super) fn step_detail(
    op: &Operation,
    before: &Bench,
    after: &Bench,
    result: &StepResult,
) -> Option<String> {
    use chemifacta_core::{electro::chlor_alkali::AnodeMaterial, nitric::lots};
    match op {
        // The kind of the sample titrated, as it stood on the bench (the
        // titration may use it up).
        Operation::NitricTitrate { lot, .. } => Some(
            match before.lots.get(lot)?.material.as_str() {
                lots::NITRIC_ACID_MATERIAL => NITRIC_ACID_DETAIL,
                lots::SULFURIC_ACID_MATERIAL => NITRIC_SULFURIC_DETAIL,
                lots::NITRE_CAKE_MATERIAL => NITRIC_CAKE_DETAIL,
                _ => "",
            }
            .to_owned(),
        ),
        Operation::HpRunSynthesisTube {
            bed_temperature_k, ..
        } => result.warnings.iter().find_map(|w| match w {
            Warning::HighPressure(e) => match e.as_ref() {
                HighPressureEvaluation::Synthesis { feed, .. } => Some(format!(
                    "{:.0},{:.0}",
                    feed.pressure_pa / chemifacta_core::high_pressure::ATM_PA,
                    bed_temperature_k - 273.15
                )),
                _ => None,
            },
            _ => None,
        }),
        Operation::RunDiaphragmCell { cell, .. } => match after.electro_cells.get(cell)? {
            chemifacta_lab::electro::ElectroCellSlot::Diaphragm(c) => Some(
                match c.anode_material {
                    AnodeMaterial::Carbon => "carbon",
                    AnodeMaterial::Magnetite => "magnetite",
                }
                .to_owned(),
            ),
            _ => None,
        },
        Operation::DyeCloth {
            cloth, dyestuff, ..
        } => {
            use chemifacta_core::dyeing::{Dyestuff, Fibre, Mordant};
            let sample = after.dye_samples.get(cloth)?;
            let fibre = match sample.fibre {
                Fibre::Wool => "wool",
                Fibre::Cotton => "cotton",
            };
            let mordant = match sample.mordant() {
                Mordant::None => "none",
                Mordant::Alum => "alum",
                Mordant::Iron => "iron",
            };
            let dyestuff = match dyestuff {
                Dyestuff::Madder => "madder",
                Dyestuff::AlizarinPaste => "alizarin_paste",
            };
            Some(format!("{fibre},{mordant},{dyestuff}"))
        }
        _ => None,
    }
}

/// ORG1d-2: the stored method of a dyeing bench record: the dyeing (cloth,
/// mordant and dyestuff) when every dyeing in it was alike, else the
/// fastness tests; `None` (the work's name) for unlike dyeings (one name
/// would compare them as the same method), cutting, oiling, mordanting,
/// soaping or looking only.
fn dyeing_method(ops: &[&Operation], details: &[String]) -> Option<String> {
    use crate::saved;
    if ops
        .iter()
        .any(|op| matches!(op, Operation::DyeCloth { .. }))
    {
        let first = details.first()?;
        if details.iter().any(|d| d != first) {
            return None;
        }
        let mut parts = first.split(',');
        return Some(saved::dyeing_dye(
            parts.next()?,
            parts.next()?,
            parts.next()?,
        ));
    }
    let mut tests: Vec<&str> = Vec::new();
    for op in ops {
        let kind = match op {
            Operation::TestLightFastness { .. } => "light",
            Operation::TestWashingFastness { .. } => "washing",
            Operation::TestRubbingFastness { .. } => "rubbing",
            _ => continue,
        };
        if !tests.contains(&kind) {
            tests.push(kind);
        }
    }
    (!tests.is_empty()).then(|| saved::dyeing_test(&tests))
}

/// ORG1e: the stored method of an organic bench record: a coal-tar or spirit
/// distillation, else the measurement of the still's stages (a total-reflux
/// sample or the calculation), else a strength by gravity; `None` (the
/// work's name) for pouring, weighing or looking only.
fn organic_method(ops: &[&Operation]) -> Option<String> {
    use crate::saved;
    use chemifacta_core::organic_still::binary::StillKind;
    let distilled = ops.iter().find_map(|op| match op {
        Operation::DistillCoalTar { settings, .. } => {
            Some(saved::organic_tar(match settings.still {
                StillKind::SimpleRetort => "retort",
                StillKind::FractionatingColumn => "column",
            }))
        }
        Operation::DistillSpirit { .. } => Some(saved::ORGANIC_SPIRIT.to_owned()),
        _ => None,
    });
    let has = |wanted: fn(&Operation) -> bool| ops.iter().any(|op| wanted(op));
    distilled
        .or_else(|| {
            has(|op| {
                matches!(
                    op,
                    Operation::SampleAtTotalReflux { .. } | Operation::CalculateStillStages { .. }
                )
            })
            .then(|| saved::ORGANIC_STAGES.to_owned())
        })
        .or_else(|| {
            has(|op| matches!(op, Operation::MeasureSpiritStrength { .. }))
                .then(|| saved::ORGANIC_GRAVITY.to_owned())
        })
}
