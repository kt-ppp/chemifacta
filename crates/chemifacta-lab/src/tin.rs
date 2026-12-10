//! MET5 tin bench: a calciner, a small reverberatory furnace, a liquation hearth, a crucible
//! for bronze, a tinning pot and a tin assay (docs/process/MET5.md).
//!
//! All chemistry is `chemifacta_core::metallurgy::tin`. The lots are the metallurgy lots in
//! `Bench::lots`, so `SampleLot`, `WeighLot` and `ReceiveLot` work here as on the other
//! metallurgy benches. True model results stay in `Warning::Metallurgy`, which `player_view`
//! redacts; the hazards of an operation are warnings the player sees. Every operation advances
//! the bench clock by the time it needs ([`operation_seconds`]). This crate holds no display
//! text.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        lot::{Component, Lot, species_molar_mass_formula},
        thermo::Species,
        tin::{
            self, BronzeSettings, TinAmounts, TinCalcineSettings, TinRefineSettings,
            TinSmeltSettings, TinThermo, TinValues, TinplateSettings,
        },
    },
};

use crate::{
    Lab, LabError,
    metallurgy::{MetallurgyEvaluation, TIN_ANALYSIS, met},
    model::*,
};

// Bench IDs (opaque; display names are catalog entries).
pub const STREAM_TIN: &str = "tin-stream";
pub const LODE: &str = "tin-lode";
pub const CHARCOAL: &str = "tin-charcoal";
pub const SCRAP: &str = "tin-scrap-iron";
pub const LIME: &str = "tin-lime";
pub const COPPER: &str = "tin-copper";
pub const BLACK_PLATE: &str = "tin-black-plate";
pub const PICKLE: &str = "tin-pickle";
pub const BALANCE: &str = "tin-balance";
pub const ROASTED: &str = "tin-roasted";
pub const CRUDE: &str = "tin-crude";
pub const SLAG: &str = "tin-slag";
pub const ROUGH: &str = "tin-rough";
pub const WASTE_SLAG: &str = "tin-waste-slag";
pub const REFINED: &str = "tin-refined";
pub const DROSS: &str = "tin-dross";
pub const BRONZE: &str = "tin-bronze";
pub const SKIMMINGS: &str = "tin-skimmings";
pub const TINPLATE: &str = "tin-plate";
pub const LIQUOR: &str = "tin-pickle-spent";

/// Stock masses, kg [provisional scenario settings].
pub const ORE_STOCK_KG: f64 = 2.0;
pub const CHARCOAL_STOCK_KG: f64 = 1.0;
pub const SCRAP_STOCK_KG: f64 = 0.2;
pub const LIME_STOCK_KG: f64 = 0.2;
pub const COPPER_STOCK_KG: f64 = 2.0;
pub const PLATE_STOCK_KG: f64 = 0.2;
pub const PICKLE_ACID_KG: f64 = 0.05;
pub const PICKLE_WATER_KG: f64 = 0.5;
/// Fixed carbon share of the bench charcoal, the rest ash [provisional].
pub const CHARCOAL_CARBON_SHARE: f64 = 0.92;
/// The tin assay: fusion, solution, precipitation, ignition and weighing, s [provisional].
pub const ASSAY_S: f64 = 5.0 * 3600.0;

/// Time a tin operation needs on the bench, from its own inputs; None for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    match op {
        Operation::CalcineTinOre { settings, .. } => settings.seconds().ok(),
        Operation::SmeltTin { settings, .. } | Operation::SmeltTinSlag { settings, .. } => {
            settings.seconds().ok()
        }
        Operation::RefineTin { settings, .. } => settings.seconds().ok(),
        Operation::CastBronze { settings, .. } => settings.seconds().ok(),
        Operation::DipTinplate { settings, .. } => settings.seconds().ok(),
        Operation::AssayTin { .. } => Some(ASSAY_S),
        _ => None,
    }
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn thermo() -> Result<&'static TinThermo, LabError> {
    static T: OnceLock<Result<TinThermo, String>> = OnceLock::new();
    T.get_or_init(|| TinThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn values() -> Result<&'static TinValues, LabError> {
    static V: OnceLock<Result<TinValues, String>> = OnceLock::new();
    V.get_or_init(|| TinValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn molar_mass_of(formula: &str) -> Result<f64, LabError> {
    species_molar_mass_formula(formula, elements()?).map_err(met)
}

fn chemical(record: &str, formula: &str, phase: &str, kg: f64) -> Result<Component, LabError> {
    Ok(Component::Chemical {
        record: record.into(),
        formula: formula.into(),
        phase: phase.into(),
        mol: kg / molar_mass_of(formula)?,
    })
}

/// The standard tin bench: stream tin and a lode concentrate, charcoal, scrap iron, lime,
/// copper, black plate, a pickle and an analytical balance [provisional stocks].
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let v = values()?;
    let mut bench = Bench::default();
    for (id, sample) in [(STREAM_TIN, "stream-tin"), (LODE, "lode-concentrate")] {
        bench.lots.insert(
            id.into(),
            tin::ore_lot(sample, ORE_STOCK_KG, v, e).map_err(met)?,
        );
    }
    let carbon_kg = CHARCOAL_STOCK_KG * CHARCOAL_CARBON_SHARE;
    bench.lots.insert(
        CHARCOAL.into(),
        Lot::new(
            "material.charcoal",
            "tin-bench-stock",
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
    let metals = [
        (
            SCRAP,
            tin::BLACK_PLATE_RECORD,
            TinAmounts {
                fe: SCRAP_STOCK_KG / molar_mass_of("Fe")?,
                ..TinAmounts::default()
            },
        ),
        (
            LIME,
            "species.legacy_024",
            TinAmounts {
                cao: LIME_STOCK_KG / molar_mass_of("CaO")?,
                ..TinAmounts::default()
            },
        ),
        (
            COPPER,
            "substance.copper",
            TinAmounts {
                cu: COPPER_STOCK_KG / molar_mass_of("Cu")?,
                ..TinAmounts::default()
            },
        ),
        (
            BLACK_PLATE,
            tin::BLACK_PLATE_RECORD,
            TinAmounts {
                fe: PLATE_STOCK_KG / molar_mass_of("Fe")?,
                ..TinAmounts::default()
            },
        ),
    ];
    for (id, record, amounts) in metals {
        bench
            .lots
            .insert(id.into(), amounts.lot(record, "tin-bench-stock"));
    }
    bench.lots.insert(
        PICKLE.into(),
        Lot::new(
            "species.legacy_047",
            "tin-bench-stock",
            vec![
                chemical("species.legacy_047", "H2SO4", "l", PICKLE_ACID_KG)?,
                chemical("species.legacy_001", "H2O", "l", PICKLE_WATER_KG)?,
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

/// MET5S: the tin stocks on another bench (the metallurgy panel's), under the same container
/// IDs. The balance is the panel's own.
pub fn add_tin_stock(bench: &mut Bench) -> Result<(), LabError> {
    bench.lots.extend(standard_bench()?.lots);
    Ok(())
}

/// A fresh standard tin bench.
pub fn tin_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench()?, seed)
}

impl Lab {
    pub(crate) fn calcine_tin_op(
        &self,
        b: &mut Bench,
        charge: &str,
        product: &str,
        settings: &TinCalcineSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, charge)?;
        let result = tin::calcine(&lot, settings, values()?, thermo()?, e).map_err(met)?;
        let seconds = settings.seconds().map_err(met)?;
        self.put_made(
            b,
            product,
            result.product_lot(&format!("tin-calcine:{charge}")),
        )?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        if result.so2_out_mol > 0.0 {
            r.warnings.push(Warning::SulfurDioxideHazard);
        }
        if result.as2o3_fume_mol > 0.0 {
            r.warnings.push(Warning::ArsenicFumeHazard);
        }
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::TinCalcine {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    fn finish_tin_smelt(
        &self,
        b: &mut Bench,
        metal: &str,
        slag: &str,
        origin: &str,
        result: tin::TinSmeltResult,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        let seconds = result.settings.seconds().map_err(met)?;
        self.put_made(b, metal, result.metal_lot(origin))?;
        self.put_made(b, slag, result.slag_lot(origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        if result.co_out_mol > 0.0 {
            r.warnings.push(Warning::CarbonMonoxideHazard);
        }
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::TinSmelt {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn smelt_tin_op(
        &self,
        b: &mut Bench,
        charge: &str,
        fuel: &str,
        metal: &str,
        slag: &str,
        settings: &TinSmeltSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, charge)?;
        let fuel_lot = self.take_lot(b, fuel)?;
        let result = tin::smelt(&lot, &fuel_lot, settings, values()?, thermo()?, e).map_err(met)?;
        self.finish_tin_smelt(b, metal, slag, &format!("tin-smelt:{charge}"), result, r)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn smelt_tin_slag_op(
        &self,
        b: &mut Bench,
        slag: &str,
        scrap: &str,
        lime: Option<&str>,
        fuel: &str,
        metal: &str,
        residue: &str,
        settings: &TinSmeltSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let slag_lot = self.take_lot(b, slag)?;
        let scrap_lot = self.take_lot(b, scrap)?;
        let lime_lot = lime.map(|id| self.take_lot(b, id)).transpose()?;
        let fuel_lot = self.take_lot(b, fuel)?;
        let result = tin::smelt_slag(
            &slag_lot,
            &scrap_lot,
            lime_lot.as_ref(),
            &fuel_lot,
            settings,
            values()?,
            thermo()?,
            e,
        )
        .map_err(met)?;
        self.finish_tin_smelt(b, metal, residue, &format!("tin-slag:{slag}"), result, r)
    }

    pub(crate) fn refine_tin_op(
        &self,
        b: &mut Bench,
        crude: &str,
        refined: &str,
        dross: &str,
        settings: &TinRefineSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, crude)?;
        let origin = format!("tin-liquation:{crude}");
        let result = tin::refine(&lot, settings, values()?, thermo()?, e).map_err(met)?;
        let seconds = settings.seconds().map_err(met)?;
        self.put_made(b, refined, result.refined_lot(&origin))?;
        self.put_made(b, dross, result.dross_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::TinRefine {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cast_bronze_op(
        &self,
        b: &mut Bench,
        copper: &str,
        tin_metal: &str,
        bronze: &str,
        skimmings: &str,
        settings: &BronzeSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let copper_lot = self.take_lot(b, copper)?;
        let tin_lot = self.take_lot(b, tin_metal)?;
        let origin = format!("bronze:{copper}");
        let result =
            tin::bronze(&copper_lot, &tin_lot, settings, values()?, thermo()?, e).map_err(met)?;
        let seconds = settings.seconds().map_err(met)?;
        self.put_made(b, bronze, result.bronze_lot(&origin))?;
        self.put_made(b, skimmings, result.skimmings_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::BronzeCast {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    /// The tin left in the pot stays in the container it came from.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dip_tinplate_op(
        &self,
        b: &mut Bench,
        plate: &str,
        pickle: &str,
        tin_metal: &str,
        tinplate: &str,
        liquor: &str,
        settings: &TinplateSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let plate_lot = self.take_lot(b, plate)?;
        let pickle_lot = self.take_lot(b, pickle)?;
        let tin_lot = self.take_lot(b, tin_metal)?;
        let origin = format!("tinning:{plate}");
        let result = tin::tinplate(
            &plate_lot,
            &pickle_lot,
            &tin_lot,
            settings,
            values()?,
            thermo()?,
            e,
        )
        .map_err(met)?;
        let seconds = settings.seconds().map_err(met)?;
        self.put_made(b, tinplate, result.tinplate_lot(&origin))?;
        self.put_made(b, tin_metal, result.pot_lot(&origin))?;
        self.put_made(b, liquor, result.liquor_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::TinPlating {
                result: Box::new(result),
                duration_s: seconds,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, seconds)
    }

    pub(crate) fn assay_tin_op(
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
        let assay = tin::assay_tin(&lot, e).map_err(met)?;
        self.advance(b, ASSAY_S)?;
        r.measurements.push(crate::instruments::measure(
            assay.sno2_kg,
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
            MetallurgyEvaluation::TinAssay {
                assay,
                duration_s: ASSAY_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        Ok(())
    }

    /// The tin mass fraction of an assayed sample from the player's weighings only.
    pub(crate) fn calculate_tin_fraction(
        &self,
        b: &Bench,
        balance: &str,
        sno2_kg: f64,
        sample_kg: f64,
    ) -> Result<Measurement, LabError> {
        let factor = molar_mass_of("Sn")? / molar_mass_of("SnO2")?;
        self.calculate_assay_fraction(b, balance, sno2_kg, sample_kg, factor, TIN_ANALYSIS)
    }
}
