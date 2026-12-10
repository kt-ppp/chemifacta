//! MET4 zinc bench: a roasting furnace, a distillation retort with its condenser, a zinc
//! assay, and the Parkes pots (docs/process/MET4.md).
//!
//! All chemistry is `chemifacta_core::metallurgy::{zinc, parkes}`. The lots are the metallurgy
//! lots in `Bench::lots`, so `SampleLot`, `WeighLot` and `ReceiveLot` work here as on the lead
//! bench (the zinc for a Parkes treatment is weighed out with `SampleLot`), and the retort
//! bullion goes to `Cupel`. True model results stay in `Warning::Metallurgy`, which
//! `player_view` redacts; the hazards of an operation are warnings the player sees. Every
//! operation advances the bench clock by the time it needs ([`operation_seconds`]). This crate
//! holds no display text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot},
        parkes::{self, CRUST_RETORT_S, DESILVER_S, DEZINC_S, ParkesAmounts, ParkesValues},
        thermo::Species,
        zinc::{self, ZincAmounts, ZincRetortSettings, ZincRoastSettings, ZincThermo, ZincValues},
    },
};

use crate::{
    Lab, LabError,
    metallurgy::{MetallurgyEvaluation, ZINC_ANALYSIS, met},
    model::*,
};

// Bench IDs (opaque; display names are catalog entries).
pub const BLENDE: &str = "zinc-blende";
pub const BLENDE_POOR: &str = "zinc-blende-poor";
pub const CALAMINE: &str = "zinc-calamine";
pub const CHARCOAL: &str = "zinc-charcoal";
pub const SPELTER_STOCK: &str = "zinc-spelter-stock";
pub const PARKES_BULLION: &str = "zinc-parkes-bullion";
pub const BALANCE: &str = "zinc-balance";
pub const ROASTED: &str = "zinc-roasted";
pub const SPELTER: &str = "zinc-spelter";
pub const BLUE_POWDER: &str = "zinc-blue-powder";
pub const RETORT_RESIDUE: &str = "zinc-retort-residue";
pub const ZINC_CHARGE: &str = "zinc-parkes-zinc";
pub const CRUST: &str = "zinc-parkes-crust";
pub const DESILVERED: &str = "zinc-desilvered-lead";
pub const RECOVERED: &str = "zinc-recovered";
pub const RECOVERED_POWDER: &str = "zinc-recovered-powder";
pub const RETORT_BULLION: &str = "zinc-retort-bullion";
pub const DROSS: &str = "zinc-retort-dross";
pub const REFINED_LEAD: &str = "zinc-refined-lead";
pub const SKIMMINGS: &str = "zinc-skimmings";

/// Stock masses, kg [provisional scenario settings].
pub const ORE_STOCK_KG: f64 = 2.0;
pub const CHARCOAL_STOCK_KG: f64 = 1.0;
pub const SPELTER_STOCK_KG: f64 = 0.2;
pub const BULLION_STOCK_KG: f64 = 2.0;
/// Silver mass fraction of the Parkes bullion, 3000 g/t, inside the printed table
/// [provisional scenario setting].
pub const BULLION_SILVER_FRACTION: f64 = 0.003;
/// Fixed carbon share of the bench charcoal, the rest ash [provisional].
pub const CHARCOAL_CARBON_SHARE: f64 = 0.92;
/// The zinc assay: dissolution, removal of iron, precipitation, ignition and weighing, s
/// [provisional].
pub const ASSAY_S: f64 = 4.0 * 3600.0;

/// Time a zinc or Parkes operation needs on the bench, from its own inputs; None for other
/// operations. The same value is added to the bench clock.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    match op {
        Operation::RoastZincOre { settings, .. } => settings.seconds().ok(),
        Operation::DistilZinc { settings, .. } => settings.seconds().ok(),
        Operation::AssayZinc { .. } => Some(ASSAY_S),
        Operation::ParkesDesilver { .. } => Some(DESILVER_S),
        Operation::DistilZincCrust { .. } => Some(CRUST_RETORT_S),
        Operation::DezincLead { .. } => Some(DEZINC_S),
        _ => None,
    }
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn thermo() -> Result<&'static ZincThermo, LabError> {
    static T: OnceLock<Result<ZincThermo, String>> = OnceLock::new();
    T.get_or_init(|| ZincThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn values() -> Result<&'static ZincValues, LabError> {
    static V: OnceLock<Result<ZincValues, String>> = OnceLock::new();
    V.get_or_init(|| ZincValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn parkes_values() -> Result<&'static ParkesValues, LabError> {
    static V: OnceLock<Result<ParkesValues, String>> = OnceLock::new();
    V.get_or_init(|| ParkesValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn molar_mass_of(formula: &str) -> Result<f64, LabError> {
    chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, elements()?).map_err(met)
}

/// The standard zinc bench: two blendes and a calamine, charcoal, zinc metal, a lead bullion
/// for the Parkes pot and an analytical balance [provisional stocks].
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let v = values()?;
    let mut bench = Bench::default();
    for (id, sample) in [
        (BLENDE, "blende"),
        (BLENDE_POOR, "blende-poor"),
        (CALAMINE, "calamine"),
    ] {
        bench.lots.insert(
            id.into(),
            zinc::ore_lot(sample, ORE_STOCK_KG, v, e).map_err(met)?,
        );
    }
    let carbon_kg = CHARCOAL_STOCK_KG * CHARCOAL_CARBON_SHARE;
    bench.lots.insert(
        CHARCOAL.into(),
        Lot::new(
            "material.charcoal",
            "zinc-bench-stock",
            vec![
                Component::Phase {
                    species: Species::Carbon,
                    mol: carbon_kg / molar_mass_of("C")?,
                },
                Component::Unresolved {
                    record: "material.wood_ash".into(),
                    mass_kg: CHARCOAL_STOCK_KG - carbon_kg,
                },
            ],
        ),
    );
    bench.lots.insert(
        SPELTER_STOCK.into(),
        ZincAmounts {
            zn: SPELTER_STOCK_KG / molar_mass_of("Zn")?,
            ..ZincAmounts::default()
        }
        .lot(zinc::SPELTER_RECORD, "zinc-bench-stock"),
    );
    bench.lots.insert(
        PARKES_BULLION.into(),
        ParkesAmounts {
            pb: BULLION_STOCK_KG * (1.0 - BULLION_SILVER_FRACTION) / molar_mass_of("Pb")?,
            ag: BULLION_STOCK_KG * BULLION_SILVER_FRACTION / molar_mass_of("Ag")?,
            ..ParkesAmounts::default()
        }
        .lot(
            chemifacta_core::metallurgy::lead::BULLION_RECORD,
            "zinc-bench-stock",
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

/// MET4S: the six zinc stocks on another bench (the metallurgy panel's), under
/// the same container IDs.
pub fn add_zinc_stock(bench: &mut Bench) -> Result<(), LabError> {
    bench.lots.extend(standard_bench()?.lots);
    Ok(())
}

/// A fresh standard zinc bench.
pub fn zinc_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench()?, seed)
}

impl Lab {
    pub(crate) fn put_made(&self, b: &mut Bench, id: &str, lot: Lot) -> Result<(), LabError> {
        if !lot.components.is_empty() {
            self.put_lot(b, id, lot)?;
        }
        Ok(())
    }

    pub(crate) fn roast_zinc_op(
        &self,
        b: &mut Bench,
        charge: &str,
        product: &str,
        settings: &ZincRoastSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, charge)?;
        let result = zinc::roast(&lot, settings, values()?, thermo()?, e).map_err(met)?;
        let seconds = settings.seconds().map_err(met)?;
        self.put_made(
            b,
            product,
            result.product_lot(&format!("zinc-roast:{charge}")),
        )?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        if result.so2_out_mol > 0.0 {
            r.warnings.push(Warning::SulfurDioxideHazard);
        }
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::ZincRoast {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn distil_zinc_op(
        &self,
        b: &mut Bench,
        charge: &str,
        fuel: &str,
        spelter: &str,
        blue_powder: &str,
        residue: &str,
        settings: &ZincRetortSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, charge)?;
        let fuel_lot = self.take_lot(b, fuel)?;
        let origin = format!("zinc-retort:{charge}");
        let result =
            zinc::retort(&lot, &fuel_lot, settings, values()?, thermo()?, e).map_err(met)?;
        let seconds = settings.seconds().map_err(met)?;
        self.put_made(b, spelter, result.spelter_lot(&origin))?;
        self.put_made(b, blue_powder, result.blue_powder_lot(&origin))?;
        self.put_made(b, residue, result.residue_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        if result.co_out_mol > 0.0 {
            r.warnings.push(Warning::CarbonMonoxideHazard);
        }
        if result.lost_to_walls_mol + result.uncondensed_mol > 0.0 {
            r.warnings.push(Warning::ZincVapourHazard);
        }
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::ZincRetort {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    pub(crate) fn assay_zinc_op(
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
        let assay = zinc::assay_zinc(&lot, e).map_err(met)?;
        self.advance(b, ASSAY_S)?;
        r.measurements.push(crate::instruments::measure(
            assay.zno_kg,
            Unit::Kilogram,
            sample,
            instrument,
            b.elapsed_s,
            &i,
            rng,
        )?);
        // The whole sample leaves the bench (filtrate and drain, precipitate discarded).
        let exchange: BTreeMap<String, f64> = assay
            .sample_elements_mol
            .iter()
            .map(|(el, n)| (el.clone(), -n))
            .collect();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::ZincAssay {
                assay,
                duration_s: ASSAY_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        Ok(())
    }

    pub(crate) fn parkes_desilver_op(
        &self,
        b: &mut Bench,
        bullion: &str,
        zinc_metal: &str,
        crust: &str,
        lead: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let bullion_lot = self.take_lot(b, bullion)?;
        let zinc_lot = self.take_lot(b, zinc_metal)?;
        let origin = format!("parkes:{bullion}");
        let result = parkes::desilver(&bullion_lot, &zinc_lot, parkes_values()?, e).map_err(met)?;
        self.put_made(b, crust, result.crust_lot(&origin))?;
        self.put_made(b, lead, result.lead_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::LeadFumeHazard);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::ParkesKettle {
                result: Box::new(result),
                duration_s: DESILVER_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, DESILVER_S)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn distil_zinc_crust_op(
        &self,
        b: &mut Bench,
        crust: &str,
        zinc_metal: &str,
        blue_powder: &str,
        bullion: &str,
        dross: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, crust)?;
        let origin = format!("zinc-crust-retort:{crust}");
        let result = parkes::retort_crust(&lot, parkes_values()?, thermo()?, e).map_err(met)?;
        self.put_made(b, zinc_metal, result.zinc_lot(&origin))?;
        self.put_made(b, blue_powder, result.blue_powder_lot(&origin))?;
        self.put_made(b, bullion, result.bullion_lot(&origin))?;
        self.put_made(b, dross, result.dross_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::ZincVapourHazard);
        r.warnings.push(Warning::LeadFumeHazard);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::ZincCrustRetort {
                result: Box::new(result),
                duration_s: CRUST_RETORT_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, CRUST_RETORT_S)
    }

    pub(crate) fn dezinc_lead_op(
        &self,
        b: &mut Bench,
        lead: &str,
        refined: &str,
        skimmings: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, lead)?;
        let origin = format!("dezincing:{lead}");
        let result = parkes::dezinc(&lot, parkes_values()?, e).map_err(met)?;
        self.put_made(b, refined, result.lead_lot(&origin))?;
        self.put_made(b, skimmings, result.skimmings_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::LeadFumeHazard);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::Dezincing {
                result: Box::new(result),
                duration_s: DEZINC_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, DEZINC_S)
    }

    /// The zinc mass fraction of an assayed sample from the player's weighings only.
    pub(crate) fn calculate_zinc_fraction(
        &self,
        b: &Bench,
        balance: &str,
        zno_kg: f64,
        sample_kg: f64,
    ) -> Result<Measurement, LabError> {
        let factor = molar_mass_of("Zn")? / molar_mass_of("ZnO")?;
        self.calculate_assay_fraction(b, balance, zno_kg, sample_kg, factor, ZINC_ANALYSIS)
    }
}
