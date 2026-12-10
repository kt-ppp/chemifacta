//! MET6 patio bench: a heap (torta) of silver ore worked with salt, blue vitriol and quicksilver
//! for days, the washing that parts the amalgam, and the retort that distils it
//! (docs/process/MET6.md).
//!
//! All chemistry is `chemifacta_core::metallurgy::amalgam`. The reagents are drawn from stock lots
//! by the shares the player sets, and what is left of each stock stays in its container. True model
//! results stay in `Warning::Metallurgy`, which `player_view` redacts; the hazards of an operation
//! are warnings the player sees. Every operation advances the bench clock by the time it needs
//! ([`operation_seconds`]). This crate holds no display text.

use std::sync::OnceLock;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::{
        amalgam::{self, AmalgamValues, BenchHeapSettings, DistilSettings, PatioAmounts},
        lot::species_molar_mass_formula,
    },
};

use crate::{
    Lab, LabError,
    metallurgy::{MetallurgyEvaluation, met},
    model::*,
};

// Bench IDs (opaque; display names are catalog entries).
pub const SULFIDE_ORE: &str = "patio-ore-sulfide";
pub const HORN_ORE: &str = "patio-ore-horn";
pub const MIXED_ORE: &str = "patio-ore-mixed";
pub const SALT: &str = "patio-salt";
pub const VITRIOL: &str = "patio-vitriol";
pub const QUICKSILVER_STOCK: &str = "patio-quicksilver-stock";
pub const AMALGAM: &str = "patio-amalgam";
pub const QUICKSILVER: &str = "patio-quicksilver";
pub const TAILINGS: &str = "patio-tailings";
pub const DISTILLED: &str = "patio-distilled";
pub const SILVER: &str = "patio-silver";

/// Stock masses, kg [provisional scenario settings].
pub const ORE_STOCK_KG: f64 = 2.0;
pub const SALT_STOCK_KG: f64 = 0.5;
pub const VITRIOL_STOCK_KG: f64 = 0.05;
pub const QUICKSILVER_STOCK_KG: f64 = 0.6;

/// Time a patio operation needs on the bench, from its own inputs; None for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    match op {
        Operation::PatioHeap { settings, .. } => settings.patio().seconds().ok(),
        Operation::DistilAmalgam { .. } => Some(amalgam::DISTIL_S),
        _ => None,
    }
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn values() -> Result<&'static AmalgamValues, LabError> {
    static V: OnceLock<Result<AmalgamValues, String>> = OnceLock::new();
    V.get_or_init(|| AmalgamValues::bundled().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn stock_lot(amounts: PatioAmounts, record: &str) -> chemifacta_core::metallurgy::lot::Lot {
    amounts.lot(record, "patio-bench-stock")
}

/// The patio stocks: three silver ores, salt, blue vitriol and quicksilver [provisional stocks].
/// The panel's bench adds them to its own (`add_patio_stock`).
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let v = values()?;
    let mut bench = Bench::default();
    for (id, sample) in [
        (SULFIDE_ORE, "silver-sulfide"),
        (HORN_ORE, "silver-horn"),
        (MIXED_ORE, "silver-mixed"),
    ] {
        bench.lots.insert(
            id.into(),
            amalgam::ore_lot(sample, ORE_STOCK_KG, v, e).map_err(met)?,
        );
    }
    let mol = |kg: f64, formula: &str| -> Result<f64, LabError> {
        Ok(kg / species_molar_mass_formula(formula, e).map_err(met)?)
    };
    bench.lots.insert(
        SALT.into(),
        stock_lot(
            PatioAmounts {
                nacl: mol(SALT_STOCK_KG, "NaCl")?,
                ..PatioAmounts::default()
            },
            "species.legacy_020",
        ),
    );
    bench.lots.insert(
        VITRIOL.into(),
        stock_lot(
            PatioAmounts {
                vitriol: mol(VITRIOL_STOCK_KG, "CuSO4·5H2O")?,
                ..PatioAmounts::default()
            },
            "substance.chalcanthite",
        ),
    );
    bench.lots.insert(
        QUICKSILVER_STOCK.into(),
        stock_lot(
            PatioAmounts {
                hg: mol(QUICKSILVER_STOCK_KG, "Hg")?,
                ..PatioAmounts::default()
            },
            amalgam::QUICKSILVER_RECORD,
        ),
    );
    Ok(bench)
}

/// MET6S: the patio stocks on another bench (the metallurgy panel's), under the same container IDs.
pub fn add_patio_stock(bench: &mut Bench) -> Result<(), LabError> {
    bench.lots.extend(standard_bench()?.lots);
    Ok(())
}

/// A fresh standard patio bench.
pub fn patio_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_metallurgy(standard_bench()?, seed)
}

impl Lab {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn patio_heap_op(
        &self,
        b: &mut Bench,
        ore: &str,
        salt: &str,
        vitriol: &str,
        mercury: &str,
        amalgam_to: &str,
        quicksilver: &str,
        tailings: &str,
        settings: &BenchHeapSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let seconds = settings.patio().seconds().map_err(met)?;
        // Check the products' places before anything is taken.
        for id in [amalgam_to, quicksilver, tailings] {
            if b.lots.contains_key(id) || b.vessels.contains_key(id) {
                return Err(LabError::Invalid(format!("container {id} is not empty")));
            }
        }
        let ore_lot = self.take_lot(b, ore)?;
        let (salt_lot, vitriol_lot, mercury_lot) = match (
            self.take_lot(b, salt),
            self.take_lot(b, vitriol),
            self.take_lot(b, mercury),
        ) {
            (Ok(s), Ok(c), Ok(m)) => (s, c, m),
            (s, c, m) => {
                // Put back whatever was taken.
                b.lots.insert(ore.into(), ore_lot);
                for (id, lot) in [(salt, s), (vitriol, c), (mercury, m)] {
                    if let Ok(lot) = lot {
                        b.lots.insert(id.into(), lot);
                    }
                }
                return Err(LabError::MissingVessel("a reagent of the heap".into()));
            }
        };
        let drawn =
            amalgam::draw_reagents(&ore_lot, &salt_lot, &vitriol_lot, &mercury_lot, settings, e);
        let outcome = drawn.and_then(|d| {
            amalgam::patio(
                &ore_lot,
                &d.salt,
                &d.vitriol,
                &d.mercury,
                &settings.patio(),
                values().map_err(|_| chemifacta_core::metallurgy::Error::Input("patio values"))?,
                e,
            )
            .map(|result| (d, result))
        });
        let (d, result) = match outcome {
            Ok(x) => x,
            Err(err) => {
                // A refused heap changes nothing.
                for (id, lot) in [
                    (ore, ore_lot),
                    (salt, salt_lot),
                    (vitriol, vitriol_lot),
                    (mercury, mercury_lot),
                ] {
                    b.lots.insert(id.into(), lot);
                }
                return Err(met(err));
            }
        };
        for (id, left) in [
            (salt, d.salt_left),
            (vitriol, d.vitriol_left),
            (mercury, d.mercury_left),
        ] {
            if let Some(lot) = left {
                b.lots.insert(id.into(), lot);
            }
        }
        let origin = format!("patio-heap:{ore}");
        self.put_made(b, amalgam_to, result.amalgam_lot(&origin))?;
        if result.quicksilver.hg > 0.0 {
            self.put_made(b, quicksilver, result.quicksilver_lot(&origin))?;
        }
        self.put_made(b, tailings, result.tailings_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::PatioHeap {
                result: Box::new(result),
                duration_s: seconds,
            },
        )));
        self.advance(b, seconds)
    }

    pub(crate) fn distil_amalgam_op(
        &self,
        b: &mut Bench,
        amalgam_from: &str,
        quicksilver: &str,
        silver: &str,
        settings: &DistilSettings,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.metallurgy()?;
        let e = &self.chemistry.elements;
        let lot = self.take_lot(b, amalgam_from)?;
        let origin = format!("amalgam-distil:{amalgam_from}");
        let result = match amalgam::distil(&lot, settings, values()?, e) {
            Ok(x) => x,
            Err(err) => {
                b.lots.insert(amalgam_from.into(), lot);
                return Err(met(err));
            }
        };
        self.put_made(b, quicksilver, result.quicksilver_lot(&origin))?;
        self.put_made(b, silver, result.silver_lot(&origin))?;
        r.warnings.push(Warning::InstantEquilibriumNoKinetics);
        r.warnings.push(Warning::MercuryVapourHazard);
        let exchange = result.atmosphere_exchange_mol.clone();
        r.warnings.push(Warning::Metallurgy(Box::new(
            MetallurgyEvaluation::AmalgamDistil {
                result: Box::new(result),
                duration_s: amalgam::DISTIL_S,
                atmosphere_exchange_mol: exchange,
            },
        )));
        self.advance(b, amalgam::DISTIL_S)
    }
}
