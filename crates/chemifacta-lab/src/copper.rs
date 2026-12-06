//! MET2b-2 copper sulfide bench: the roast of a chalcopyrite ore, the matte
//! smelting of the roasted ore with its fluxes, and the converter that blows
//! the matte to blister copper (docs/process/MET2b-2.md).
//!
//! All chemistry is `chemifacta_core::metallurgy::copper_sulfide`. The lots
//! are the metallurgy lots in `Bench::lots`, so `SampleLot`, `WeighLot` and
//! `ReceiveLot` work here as on the metallurgy bench. True model results stay
//! in `Warning::Metallurgy`, which `player_view` redacts; the player sees the
//! balance's readings. A refusal carries a key (`refusal.copper_...`) as its
//! message: the screen words it, this crate holds no display text. Every
//! operation advances the bench clock by the time it needs
//! ([`operation_seconds`]) for the research-time model (RT1).

use std::sync::OnceLock;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::copper_sulfide::{
        self as cu, CopperThermo, MatteSettings, RoastSettings, Values, converter_seconds,
    },
};

use crate::{
    Lab, LabError,
    metallurgy::{MetallurgyEvaluation, met},
    model::*,
};

// Bench IDs (opaque; display names are catalog entries).
pub const ORE_DEPOSIT: &str = "copper-ore-deposit";
pub const ORE_RICH: &str = "copper-ore-rich";
pub const ORE_PYRITIC: &str = "copper-ore-pyritic";
pub const FLUX_IRON: &str = "copper-flux-iron";
pub const FLUX_SILICA: &str = "copper-flux-silica";
pub const FLUX_LIMESTONE: &str = "copper-flux-limestone";
pub const CALCINE: &str = "copper-calcine";
pub const MATTE: &str = "copper-matte";
pub const MATTE_SLAG: &str = "copper-matte-slag";
pub const BLISTER: &str = "copper-blister";
pub const CONVERTER_SLAG: &str = "copper-converter-slag";
pub const BALANCE: &str = "copper-balance";

/// Each ore sample of the standard bench, kg [provisional scenario setting].
pub const ORE_STOCK_KG: f64 = 1.0;
/// Each flux of the standard bench, kg [provisional scenario setting].
pub const FLUX_STOCK_KG: f64 = 2.0;

fn values() -> Result<&'static Values, LabError> {
    static V: OnceLock<Result<Values, String>> = OnceLock::new();
    V.get_or_init(|| Values::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn thermo() -> Result<&'static CopperThermo, LabError> {
    static T: OnceLock<Result<CopperThermo, String>> = OnceLock::new();
    T.get_or_init(|| CopperThermo::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// Time a copper operation needs on the bench, from its own inputs; None for
/// other operations. The same value is added to the bench clock.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let v = values().ok()?;
    match op {
        Operation::FireCopperRoast { settings, .. } => settings.seconds(v).ok(),
        Operation::FireCopperMatteFurnace { settings, .. } => settings.seconds(v).ok(),
        Operation::BlowCopperConverter { .. } => Some(converter_seconds(v)),
        _ => None,
    }
}

/// The standard copper bench: three ore samples and three fluxes
/// [provisional stocks, data/metallurgy/copper-ores.toml] and an analytical
/// balance.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let mut bench = Bench::default();
    for (id, sample) in [
        (ORE_DEPOSIT, "deposit"),
        (ORE_RICH, "rich"),
        (ORE_PYRITIC, "pyritic"),
    ] {
        bench.lots.insert(
            id.into(),
            cu::ore_lot(sample, ORE_STOCK_KG, e).map_err(met)?,
        );
    }
    bench.lots.insert(
        FLUX_IRON.into(),
        cu::iron_flux_lot(FLUX_STOCK_KG, e).map_err(met)?,
    );
    bench.lots.insert(
        FLUX_SILICA.into(),
        cu::silica_flux_lot(FLUX_STOCK_KG, e).map_err(met)?,
    );
    bench.lots.insert(
        FLUX_LIMESTONE.into(),
        cu::limestone_lot(FLUX_STOCK_KG, e).map_err(met)?,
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

/// MET2S-1: the copper bench's ore and flux stocks on another bench (the
/// metallurgy panel's), under the same container IDs [provisional stocks].
pub fn add_copper_stock(bench: &mut Bench) -> Result<(), LabError> {
    let standard = standard_bench()?;
    for (id, lot) in standard.lots {
        bench.lots.entry(id).or_insert(lot);
    }
    Ok(())
}

/// A fresh standard copper bench.
pub fn copper_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench()?, seed)
}

impl Lab {
    pub(crate) fn fire_copper_roast(
        &self,
        b: &mut Bench,
        charge: &str,
        calcine: &str,
        settings: &RoastSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let lot = self.take_lot(b, charge)?;
        let result = cu::roast(
            &lot,
            settings,
            thermo()?,
            values()?,
            &self.chemistry.elements,
        )
        .map_err(met)?;
        self.put_lot(b, calcine, result.calcine.clone())?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let (duration_s, exchange) = (result.duration_s, result.atmosphere_exchange_mol.clone());
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::CopperRoast {
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, duration_s)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fire_copper_matte_furnace(
        &self,
        b: &mut Bench,
        calcine: &str,
        fluxes: &[String],
        matte: &str,
        slag: &str,
        settings: &MatteSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let charge = self.take_lot(b, calcine)?;
        let mut flux_lots = Vec::new();
        for id in fluxes {
            flux_lots.push(self.take_lot(b, id)?);
        }
        let flux_refs: Vec<_> = flux_lots.iter().collect();
        let result = cu::matte_smelt(
            &charge,
            &flux_refs,
            settings,
            values()?,
            &self.chemistry.elements,
        )
        .map_err(met)?;
        self.put_lot(b, matte, result.matte.clone())?;
        self.put_lot(b, slag, result.slag.clone())?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let (duration_s, exchange) = (result.duration_s, result.atmosphere_exchange_mol.clone());
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::CopperMatte {
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, duration_s)
    }

    pub(crate) fn blow_copper_converter(
        &self,
        b: &mut Bench,
        matte: &str,
        fluxes: &[String],
        blister: &str,
        slag: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let charge = self.take_lot(b, matte)?;
        let mut flux_lots = Vec::new();
        for id in fluxes {
            flux_lots.push(self.take_lot(b, id)?);
        }
        let flux_refs: Vec<_> = flux_lots.iter().collect();
        let result =
            cu::convert(&charge, &flux_refs, values()?, &self.chemistry.elements).map_err(met)?;
        self.put_lot(b, blister, result.blister.clone())?;
        self.put_lot(b, slag, result.slag.clone())?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        let (duration_s, exchange) = (result.duration_s, result.atmosphere_exchange_mol.clone());
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::CopperConverter {
                result: Box::new(result),
                duration_s,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, duration_s)
    }
}
