//! MET5 mercury bench: a roasting furnace with its condensers, the lime retort of the assay,
//! a mixing barrel and a subliming retort for vermilion (docs/process/MET5.md).
//!
//! All chemistry is `chemifacta_core::metallurgy::mercury`. The lots are the metallurgy lots
//! in `Bench::lots`. True model results stay in `Warning::Metallurgy`, which `player_view`
//! redacts; the hazards of an operation are warnings the player sees. Every operation
//! advances the bench clock by the time it needs ([`operation_seconds`]). This crate holds no
//! display text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot, species_molar_mass_formula},
        mercury::{
            self, GRIND_S, MercuryAmounts, MercuryRoastSettings, MercuryThermo, MercuryValues,
            SublimeSettings,
        },
    },
};

use crate::{
    Lab, LabError,
    metallurgy::{MERCURY_ANALYSIS, MetallurgyEvaluation, met},
    model::*,
};

// Bench IDs (opaque; display names are catalog entries).
pub const RICH_ORE: &str = "mercury-ore-rich";
pub const POOR_ORE: &str = "mercury-ore-poor";
pub const QUICKSILVER_STOCK: &str = "mercury-quicksilver-stock";
pub const SULFUR: &str = "mercury-sulfur";
pub const BALANCE: &str = "mercury-balance";
pub const QUICKSILVER: &str = "mercury-quicksilver";
pub const SOOT: &str = "mercury-soot";
pub const RESIDUE: &str = "mercury-burnt-ore";
pub const ETHIOPS: &str = "mercury-ethiops";
pub const VERMILION: &str = "mercury-vermilion";
pub const DISTILLED: &str = "mercury-distilled";
pub const RETORT_RESIDUE: &str = "mercury-retort-residue";

/// Stock masses, kg [provisional scenario settings].
pub const ORE_STOCK_KG: f64 = 2.0;
pub const QUICKSILVER_STOCK_KG: f64 = 0.84;
pub const SULFUR_STOCK_KG: f64 = 0.16;
/// The lime assay: charging, distilling, collecting and weighing, s [provisional].
pub const ASSAY_S: f64 = 3.0 * 3600.0;

/// Time a mercury operation needs on the bench, from its own inputs; None for other
/// operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    match op {
        Operation::RoastCinnabar { settings, .. } => settings.seconds().ok(),
        Operation::AssayMercury { .. } => Some(ASSAY_S),
        Operation::GrindEthiops { .. } => Some(GRIND_S),
        Operation::SublimeVermilion { settings, .. } => settings.seconds().ok(),
        _ => None,
    }
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn thermo() -> Result<&'static MercuryThermo, LabError> {
    static T: OnceLock<Result<MercuryThermo, String>> = OnceLock::new();
    T.get_or_init(|| MercuryThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn values() -> Result<&'static MercuryValues, LabError> {
    static V: OnceLock<Result<MercuryValues, String>> = OnceLock::new();
    V.get_or_init(|| MercuryValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn molar_mass_of(formula: &str) -> Result<f64, LabError> {
    species_molar_mass_formula(formula, elements()?).map_err(met)
}

/// The standard mercury bench: a rich and a poor ore, quicksilver, brimstone and an
/// analytical balance [provisional stocks].
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let v = values()?;
    let mut bench = Bench::default();
    for (id, sample) in [(RICH_ORE, "cinnabar-rich"), (POOR_ORE, "cinnabar-poor")] {
        bench.lots.insert(
            id.into(),
            mercury::ore_lot(sample, ORE_STOCK_KG, v, e).map_err(met)?,
        );
    }
    bench.lots.insert(
        QUICKSILVER_STOCK.into(),
        MercuryAmounts {
            hg: QUICKSILVER_STOCK_KG / molar_mass_of("Hg")?,
            ..MercuryAmounts::default()
        }
        .lot(mercury::QUICKSILVER_RECORD, "mercury-bench-stock"),
    );
    bench.lots.insert(
        SULFUR.into(),
        Lot::new(
            "species.legacy_063",
            "mercury-bench-stock",
            vec![Component::Chemical {
                record: "species.legacy_063".into(),
                formula: "S".into(),
                phase: "s".into(),
                mol: SULFUR_STOCK_KG / molar_mass_of("S")?,
            }],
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

/// MET5S: the mercury stocks on another bench (the metallurgy panel's), under the same container
/// IDs. The balance is the panel's own.
pub fn add_mercury_stock(bench: &mut Bench) -> Result<(), LabError> {
    bench.lots.extend(standard_bench()?.lots);
    Ok(())
}

/// A fresh standard mercury bench.
pub fn mercury_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench()?, seed)
}

impl Lab {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn roast_cinnabar_op(
        &self,
        b: &mut Bench,
        charge: &str,
        quicksilver: &str,
        soot: &str,
        residue: &str,
        settings: &MercuryRoastSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, charge)?;
        let origin = format!("cinnabar-roast:{charge}");
        let result = mercury::roast(&lot, settings, values()?, thermo()?, e).map_err(met)?;
        let seconds = settings.seconds().map_err(met)?;
        self.put_made(b, quicksilver, result.quicksilver_lot(&origin))?;
        self.put_made(b, soot, result.soot_lot(&origin))?;
        self.put_made(b, residue, result.residue_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        if result.vapour_to_air_mol + result.to_walls_mol > 0.0 {
            r.warnings.push(Warning::MercuryVapourHazard);
        }
        if result.so2_out_mol > 0.0 {
            r.warnings.push(Warning::SulfurDioxideHazard);
        }
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::CinnabarRoast {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    pub(crate) fn assay_mercury_op(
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
            return Err(LabError::Invalid("weigh the mercury on a balance".into()));
        }
        let lot = self.take_lot(b, sample)?;
        let assay = mercury::assay_mercury(&lot, e).map_err(met)?;
        self.advance(b, ASSAY_S)?;
        r.measurements.push(crate::instruments::measure(
            assay.hg_kg,
            Unit::Kilogram,
            sample,
            instrument,
            b.elapsed_s,
            &i,
            rng,
        )?);
        r.warnings.push(Warning::MercuryVapourHazard);
        // The whole sample leaves the bench (the mercury put by, the residue discarded).
        let exchange: BTreeMap<String, f64> = assay
            .sample_elements_mol
            .iter()
            .map(|(el, n)| (el.clone(), -n))
            .collect();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::MercuryAssay {
                assay,
                duration_s: ASSAY_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        Ok(())
    }

    pub(crate) fn grind_ethiops_op(
        &self,
        b: &mut Bench,
        mercury_metal: &str,
        sulfur: &str,
        ethiops: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let metal = self.take_lot(b, mercury_metal)?;
        let brimstone = self.take_lot(b, sulfur)?;
        let result = mercury::grind(&metal, &brimstone, thermo()?, e).map_err(met)?;
        self.put_made(
            b,
            ethiops,
            result.ethiops_lot(&format!("ethiops:{mercury_metal}")),
        )?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::MercuryVapourHazard);
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Ethiops {
                result: Box::new(result),
                duration_s: GRIND_S,
            },
        )));
        self.advance(b, GRIND_S)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sublime_vermilion_op(
        &self,
        b: &mut Bench,
        ethiops: &str,
        vermilion: &str,
        quicksilver: &str,
        residue: &str,
        settings: &SublimeSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, ethiops)?;
        let origin = format!("vermilion:{ethiops}");
        let result = mercury::sublime(&lot, settings, values()?, thermo()?, e).map_err(met)?;
        let seconds = settings.seconds().map_err(met)?;
        self.put_made(b, vermilion, result.vermilion_lot(&origin))?;
        self.put_made(b, quicksilver, result.quicksilver_lot(&origin))?;
        self.put_made(b, residue, result.residue_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::MercuryVapourHazard);
        if result.so2_out_mol > 0.0 {
            r.warnings.push(Warning::SulfurDioxideHazard);
        }
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Vermilion {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    /// The mercury mass fraction of an assayed sample from the player's weighings only.
    pub(crate) fn calculate_mercury_fraction(
        &self,
        b: &Bench,
        balance: &str,
        hg_kg: f64,
        sample_kg: f64,
    ) -> Result<Measurement, LabError> {
        self.calculate_assay_fraction(b, balance, hg_kg, sample_kg, 1.0, MERCURY_ANALYSIS)
    }
}
