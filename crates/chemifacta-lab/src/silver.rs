//! MET3b-1 silver bench: a cupellation furnace, a small furnace that reduces
//! litharge with carbon, and a Pattinson pot (docs/process/MET3b-1.md).
//!
//! All chemistry is `chemifacta_core::metallurgy::silver`. The lots are the
//! metallurgy lots in `Bench::lots`, so `SampleLot`, `WeighLot` and
//! `ReceiveLot` work here as on the lead bench; a fire assay of silver is a
//! cupellation of a small sample whose bead is weighed. True model results
//! stay in `Warning::Metallurgy`, which `player_view` redacts. Every
//! operation advances the bench clock by the time it needs
//! ([`operation_seconds`]). This crate holds no display text.

use std::sync::OnceLock;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        lead::{Amounts, LeadThermo},
        lot::{Component, Lot},
        silver::{
            self, CUPEL_S, CupelSettings, PATTINSON_S, PattinsonSettings, REDUCE_S, ReduceSettings,
            SilverValues, cupel, pattinson_step, reduce_litharge,
        },
        thermo::Species,
    },
};

use crate::{
    Lab, LabError,
    metallurgy::{MetallurgyEvaluation, met},
    model::*,
};

// Bench IDs (opaque; display names are catalog entries).
pub const BULLION_POOR: &str = "silver-bullion-poor";
pub const BULLION_RICH: &str = "silver-bullion-rich";
pub const CHARCOAL: &str = "silver-charcoal";
pub const BALANCE: &str = "silver-balance";
pub const CUPEL_CHARGE: &str = "silver-cupel-charge";
pub const DORE: &str = "silver-dore";
pub const LITHARGE: &str = "silver-litharge";
pub const HEARTH_LEAD: &str = "silver-hearth-lead";
pub const FURNACE_FUEL: &str = "silver-furnace-fuel";
pub const REDUCED_LEAD: &str = "silver-reduced-lead";
pub const REDUCTION_RESIDUE: &str = "silver-reduction-residue";
pub const POT_MELT: &str = "silver-pot-melt";
pub const POT_CRYSTALS: &str = "silver-pot-crystals";
pub const POT_ENRICHED: &str = "silver-pot-enriched";
pub const POT_SKIMMINGS: &str = "silver-pot-skimmings";

/// Silver mass fraction of the bench's two bullions [provisional scenario
/// settings]: a poor lead of about 8 oz/ton (the source's example of
/// Pattinson's lead, 0.026 %) and a rich one at 1.5 % (near the 2.25 % limit).
pub const POOR_SILVER_FRACTION: f64 = 0.00026;
pub const RICH_SILVER_FRACTION: f64 = 0.015;
/// Each stock's mass, kg [provisional scenario setting].
pub const BULLION_STOCK_KG: f64 = 2.0;
pub const CHARCOAL_STOCK_KG: f64 = 0.5;
/// Fixed carbon share of the bench charcoal and its ash [provisional].
pub const CHARCOAL_CARBON_SHARE: f64 = 0.92;

/// Time a silver operation needs on the bench, from its own inputs; None for
/// other operations. The same value is added to the bench clock.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    match op {
        Operation::Cupel { .. } => Some(CUPEL_S),
        Operation::ReduceLitharge { .. } => Some(REDUCE_S),
        Operation::PattinsonStep { .. } => Some(PATTINSON_S),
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

fn values() -> Result<&'static SilverValues, LabError> {
    static V: OnceLock<Result<SilverValues, String>> = OnceLock::new();
    V.get_or_init(|| SilverValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn bullion_lot(kg: f64, silver_fraction: f64) -> Result<Lot, LabError> {
    let e = elements()?;
    Ok(Amounts {
        pb: kg * (1.0 - silver_fraction) / molar_mass_of("Pb", e)?,
        ag: kg * silver_fraction / molar_mass_of("Ag", e)?,
        ..Amounts::default()
    }
    .lot(silver::BULLION_RECORD, "silver-bench-stock"))
}

fn molar_mass_of(formula: &str, e: &ElementTable) -> Result<f64, LabError> {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, e).map_err(met)
}

/// The standard silver bench: a poor and a rich lead bullion, charcoal and
/// an analytical balance [provisional stocks].
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let mut bench = Bench::default();
    bench.lots.insert(
        BULLION_POOR.into(),
        bullion_lot(BULLION_STOCK_KG, POOR_SILVER_FRACTION)?,
    );
    bench.lots.insert(
        BULLION_RICH.into(),
        bullion_lot(BULLION_STOCK_KG, RICH_SILVER_FRACTION)?,
    );
    let carbon_kg = CHARCOAL_STOCK_KG * CHARCOAL_CARBON_SHARE;
    bench.lots.insert(
        CHARCOAL.into(),
        Lot::new(
            "material.charcoal",
            "silver-bench-stock",
            vec![
                Component::Phase {
                    species: Species::Carbon,
                    mol: carbon_kg / molar_mass_of("C", e)?,
                },
                Component::Unresolved {
                    record: "material.wood_ash".into(),
                    mass_kg: CHARCOAL_STOCK_KG - carbon_kg,
                },
            ],
        ),
    );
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

/// MET3S: the two bullion stocks of the silver bench on another bench (the
/// metallurgy panel's), under the same container IDs [provisional stocks].
pub fn add_bullion_stock(bench: &mut Bench) -> Result<(), LabError> {
    bench.lots.insert(
        BULLION_POOR.into(),
        bullion_lot(BULLION_STOCK_KG, POOR_SILVER_FRACTION)?,
    );
    bench.lots.insert(
        BULLION_RICH.into(),
        bullion_lot(BULLION_STOCK_KG, RICH_SILVER_FRACTION)?,
    );
    Ok(())
}

/// A fresh standard silver bench.
pub fn silver_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench()?, seed)
}

fn put_if_present(lab: &Lab, b: &mut Bench, id: &str, lot: Lot) -> Result<(), LabError> {
    if !lot.components.is_empty() {
        lab.put_lot(b, id, lot)?;
    }
    Ok(())
}

impl Lab {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cupel_op(
        &self,
        b: &mut Bench,
        charge: &str,
        dore: &str,
        litharge: &str,
        hearth: &str,
        settings: &CupelSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, charge)?;
        let origin = format!("cupellation:{charge}");
        let result = cupel(&lot, settings, values()?, e).map_err(met)?;
        put_if_present(self, b, dore, result.alloy_lot(&origin))?;
        put_if_present(self, b, litharge, result.litharge_lot(&origin))?;
        put_if_present(self, b, hearth, result.hearth_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Cupellation {
                result: Box::new(result),
                duration_s: CUPEL_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, CUPEL_S)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reduce_litharge_op(
        &self,
        b: &mut Bench,
        litharge: &str,
        fuel: &str,
        lead: &str,
        residue: &str,
        settings: &ReduceSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lit = self.take_lot(b, litharge)?;
        let fuel_lot = self.take_lot(b, fuel)?;
        let origin = format!("litharge-reduction:{litharge}");
        let result =
            reduce_litharge(&lit, &fuel_lot, settings, values()?, thermo()?, e).map_err(met)?;
        put_if_present(self, b, lead, result.metal_lot(&origin))?;
        put_if_present(self, b, residue, result.residue_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::LithargeReduction {
                result: Box::new(result),
                duration_s: REDUCE_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, REDUCE_S)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pattinson_op(
        &self,
        b: &mut Bench,
        melt: &str,
        crystals: &str,
        enriched: &str,
        skimmings: &str,
        settings: &PattinsonSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, melt)?;
        let origin = format!("pattinson:{melt}");
        let result = pattinson_step(&lot, settings, values()?, thermo()?, e).map_err(met)?;
        put_if_present(self, b, crystals, result.crystals_lot(&origin))?;
        put_if_present(self, b, enriched, result.enriched_lot(&origin))?;
        put_if_present(self, b, skimmings, result.skimmings_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Pattinson {
                result: Box::new(result),
                duration_s: PATTINSON_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, PATTINSON_S)
    }
}
