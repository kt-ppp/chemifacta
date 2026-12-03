//! MET3a-1 lead bench: a small reverberatory test furnace (roast in air,
//! then the reaction stage with the air shut), and the wet gravimetric lead
//! assay (docs/process/MET3a-1.md).
//!
//! All chemistry is `chemifacta_core::metallurgy::lead`. The lots are the
//! metallurgy lots in `Bench::lots`, so `SampleLot`, `WeighLot` and
//! `ReceiveLot` work here as on the metallurgy bench. True model results stay
//! in `Warning::Metallurgy`, which `player_view` redacts; the player sees the
//! balance's readings. Every operation advances the bench clock by the time it
//! needs ([`operation_seconds`]) for the research-time model (RT1). This
//! crate holds no display text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::lead::{
        self, LeadAssay, LeadThermo, ReverbSettings, So2Equilibrium, assay_lead, ore_lot,
        reverberatory,
    },
};

use crate::{
    Lab, LabError,
    metallurgy::{MetallurgyEvaluation, met},
    model::*,
};

// Bench IDs (opaque; display names are catalog entries).
pub const ORE_CONCENTRATE: &str = "lead-ore-concentrate";
pub const ORE_ORDINARY: &str = "lead-ore-ordinary";
pub const ORE_ZINC_PYRITE: &str = "lead-ore-zinc-pyrite";
pub const CHARGE: &str = "lead-charge";
pub const BULLION: &str = "lead-bullion";
pub const RESIDUE: &str = "lead-residue";
pub const DUST: &str = "lead-dust";
pub const ASSAY_SAMPLE: &str = "lead-assay-sample";
pub const BALANCE: &str = "lead-balance";

/// Each ore sample of the standard bench, kg [provisional scenario setting].
pub const ORE_STOCK_KG: f64 = 1.0;

/// Dissolving, precipitating with sulfuric acid, filtering, washing, drying
/// and cooling the PbSO4 of one assay, s [provisional].
pub const ASSAY_S: f64 = 1800.0 + 3600.0 + 1800.0 + 3600.0 + 1800.0;

/// Time a lead operation needs on the bench, from its own inputs; None for
/// other operations. The same value is added to the bench clock.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    match op {
        Operation::FireLeadFurnace { settings, .. } => settings.seconds().ok(),
        Operation::AssayLead { .. } => Some(ASSAY_S),
        _ => None,
    }
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn thermo() -> Result<&'static LeadThermo, LabError> {
    static T: OnceLock<Result<LeadThermo, String>> = OnceLock::new();
    T.get_or_init(|| LeadThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn so2() -> Result<&'static So2Equilibrium, LabError> {
    static S: OnceLock<Result<So2Equilibrium, String>> = OnceLock::new();
    S.get_or_init(|| So2Equilibrium::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// The standard lead bench: three ore samples [provisional stocks,
/// data/metallurgy/lead-ores.toml] and an analytical balance.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let mut bench = Bench::default();
    for (id, sample) in [
        (ORE_CONCENTRATE, "concentrate"),
        (ORE_ORDINARY, "ordinary"),
        (ORE_ZINC_PYRITE, "zinc-pyrite"),
    ] {
        bench
            .lots
            .insert(id.into(), ore_lot(sample, ORE_STOCK_KG, e).map_err(met)?);
    }
    // Scenario instrument assumption [provisional]: 0.1 mg balance.
    bench.instruments.insert(
        BALANCE.into(),
        Instrument {
            kind: InstrumentKind::Balance,
            resolution: 1e-7,
            random_half_width: 1e-7,
            systematic_bias: 0.0,
            calibration: Calibration::Calibrated,
            uncalibrated_bias: 0.0,
        },
    );
    Ok(bench)
}

/// A fresh standard lead bench.
pub fn lead_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench()?, seed)
}

impl Lab {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fire_lead_furnace(
        &self,
        b: &mut Bench,
        charge: &str,
        bullion: &str,
        residue: &str,
        dust: &str,
        settings: &ReverbSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let duration_s = settings.seconds().map_err(met)?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, charge)?;
        let result = reverberatory(&lot, settings, thermo()?, so2()?, e).map_err(met)?;
        for (id, amounts, material) in [
            (bullion, &result.bullion, lead::BULLION_RECORD),
            (residue, &result.residue, lead::RESIDUE_RECORD),
            (dust, &result.dust, lead::DUST_RECORD),
        ] {
            let product = amounts.lot(material, &format!("lead-furnace:{charge}"));
            if !product.components.is_empty() {
                self.put_lot(b, id, product)?;
            }
        }
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::LeadFurnace {
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, duration_s)
    }

    /// The sample is dissolved and its lead weighed as PbSO4 on `instrument`;
    /// the sample and the precipitate are used up.
    pub(crate) fn assay_lead_op(
        &self,
        b: &mut Bench,
        sample: &str,
        instrument: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let i = b
            .instruments
            .get(instrument)
            .ok_or_else(|| LabError::MissingEquipment(instrument.into()))?
            .clone();
        if i.kind != InstrumentKind::Balance {
            return Err(LabError::Invalid(
                "weigh the precipitate on a balance".into(),
            ));
        }
        let lot = self.take_lot(b, sample)?;
        let assay: LeadAssay = assay_lead(&lot, e).map_err(met)?;
        self.advance(b, ASSAY_S)?;
        r.measurements.push(crate::instruments::measure(
            assay.pbso4_kg,
            Unit::Kilogram,
            sample,
            instrument,
            b.elapsed_s,
            &i,
            rng,
        )?);
        // The whole sample leaves the bench (filtrate and drain, precipitate
        // discarded): every element of the lot is given to the room.
        let exchange: BTreeMap<String, f64> = assay
            .sample_elements_mol
            .iter()
            .map(|(el, n)| (el.clone(), -n))
            .collect();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::LeadAssay {
                assay,
                duration_s: ASSAY_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        Ok(())
    }
}
