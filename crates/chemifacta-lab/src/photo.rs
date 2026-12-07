//! ADV1c the photographic bench (silver chloride paper and plates, Talbot 1839; physical
//! development, Archer and Hunt; fixing) and the silver mirror (Liebig 1835), on the
//! electrochemistry bench's apparatus:
//! - pour solutions together (`MixPhotoSolutions`), dissolve silver in nitric acid
//!   (`DissolveSilverInAcid`);
//! - coat a sheet (`CoatPhotoSheet`), expose it through a step wedge (`ExposePhotoSheet`), hold it
//!   in a bath (`ImmersePhotoSheet`: developer, fixing bath, rinse) and read the density of a step
//!   (`ReadPhotoDensity`, `WeighPhotoSheet`);
//! - stand a plate in ammoniacal silver with a reducer (`MakeSilverMirror`, `ReadMirror`);
//! - take silver out of a used bath with iron (`RecoverSilverWithIron`).
//!
//! Chemistry stays in `chemifacta_core::photo`; truths go into `Warning::Electro` (redacted by
//! `player_view`); what the player sees are `ElectroObservation`s with keys, no text. Every
//! operation advances the clock. Chlorine and oxides of nitrogen go to the hood.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    formula::Formula,
    metallurgy::lot::Lot,
    photo::{
        LightSource, MirrorReport, Reducer, Substrate,
        bromine::{SaltReport, StripReport},
        emulsion::{EmulsionReport, PlateReport, RipenReport, WashReport},
        mirror::thickness_nm,
        params::{PHOTO_SOURCE, params},
        process::{self, DissolveReport, RecoverReport},
        sheet::{CoatReport, ExposeReport, ImmerseReport, PhotoSheet},
        species::{
            AMMONIACAL_SILVER, BROMIDE_SALT, IRON_WIRE, Inv, NITRIC_ACID_MATERIAL, SILVER_MATERIAL,
            SILVER_NITRATE_SOLUTION, SILVER_SLUDGE, SOLUTION, Sp, WATER_MATERIAL,
        },
        view::{self, LiquidView, SheetView},
    },
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        self, BALANCE, ElectroCellSlot, ElectroEvaluation, ElectroObservation, THERMOMETER,
        check_cell_or_lot_empty, core, reading, take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the ADV1c bench (replay selects it).
pub const MODEL_TAG: &str = "ADV1c-photo-silver-USGS-B2131-PHREEQC-ICT5";

// Stocks and apparatus (opaque IDs; no UI strings).
pub const WATER: &str = "ph-water";
pub const SALT: &str = "ph-salt";
pub const COPPERAS: &str = "ph-copperas";
pub const THIOSULFATE: &str = "ph-thiosulfate";
pub const AMMONIA: &str = "ph-ammonia";
pub const LYE: &str = "ph-lye";
pub const FORMALDEHYDE: &str = "ph-formaldehyde";
pub const SUGAR: &str = "ph-sugar";
pub const NITRIC_ACID: &str = "ph-nitric-acid";
pub const SILVER: &str = "ph-silver";
pub const IRON: &str = "ph-iron";
pub const DENSITOMETER: &str = "ph-densitometer";
pub const REFLECTOMETER: &str = "ph-reflectometer";
/// The thermometer of the electrochemistry bench, which this bench uses.
pub const THERMOMETER_ID: &str = THERMOMETER;

/// Marker in the origin of an ammoniacal silver lot: the clock when it was made, s.
const MADE_AT: &str = "ammoniacal_silver@";

/// What is seen while working that is not a plain look.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PhotoEvent {
    /// The ammoniacal silver solution stood longer than is safe (a danger warning only: the
    /// model carries no explosive solid).
    AmmoniacalSilverStoodLong,
    /// The clouded liquid left after a mirror: silver that went into the liquid.
    SludgeInLiquid,
    /// ADV1f-3: the salts left in the jelly crystallised when the plate dried.
    CrystalsOnPlate,
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PhotoEvaluation {
    Mix {
        duration_s: f64,
    },
    Dissolve {
        report: DissolveReport,
        gas_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Coat {
        report: CoatReport,
        duration_s: f64,
    },
    Expose {
        report: ExposeReport,
        duration_s: f64,
    },
    Immerse {
        report: ImmerseReport,
        duration_s: f64,
    },
    Density {
        density: f64,
        duration_s: f64,
    },
    Weigh {
        silver_mol: f64,
    },
    Mirror {
        report: MirrorReport,
        duration_s: f64,
    },
    ReadMirror {
        thickness_nm: f64,
        transmittance: f64,
        reflectance: f64,
    },
    Recover {
        report: RecoverReport,
        duration_s: f64,
    },
    /// ADV1f-3 (the dry-plate bench).
    Strip {
        report: StripReport,
        duration_s: f64,
    },
    BromideSalt {
        report: SaltReport,
        duration_s: f64,
    },
    AssayBromide {
        bromine: f64,
        chlorine: f64,
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Emulsify {
        report: EmulsionReport,
        duration_s: f64,
    },
    Ripen {
        report: RipenReport,
        duration_s: f64,
    },
    WashEmulsion {
        report: WashReport,
        duration_s: f64,
    },
    CoatPlate {
        report: PlateReport,
        duration_s: f64,
    },
}

impl PhotoEvaluation {
    /// Elements leaving the bench (negative) or entering it (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Expose { report, .. } if report.chlorine_mol > 0.0 => {
                BTreeMap::from([("Cl".to_owned(), -2.0 * report.chlorine_mol)])
            }
            Self::Dissolve { gas_mol, .. } => {
                let mut out: BTreeMap<String, f64> = BTreeMap::new();
                if let Ok(el) = ElementTable::builtin() {
                    for (g, n) in gas_mol {
                        if let Ok(f) = Formula::parse(g, &el) {
                            for (e, k) in f.composition() {
                                *out.entry(e.to_string()).or_insert(0.0) -= f64::from(*k) * n;
                            }
                        }
                    }
                }
                out
            }
            // The bittern's trace of bromide, entered from outside the ledger of salts.
            Self::Strip { report, .. } => report.outside_input_mol.clone(),
            Self::BromideSalt { report, .. } => boiled_off(report.evaporated_water_mol),
            Self::CoatPlate { report, .. } => boiled_off(report.evaporated_water_mol),
            Self::AssayBromide { drained_mol, .. } => drained_mol.clone(),
            _ => BTreeMap::new(),
        }
    }
}

/// Water that leaves the bench as vapour.
fn boiled_off(water_mol: f64) -> BTreeMap<String, f64> {
    BTreeMap::from([
        ("H".to_owned(), -2.0 * water_mol),
        ("O".to_owned(), -water_mol),
    ])
}

/// Time an ADV1c operation needs, s. `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::MixPhotoSolutions { .. } => Some(t.prepare_s),
        Operation::DissolveSilverInAcid { .. } => Some(t.dissolve_s),
        Operation::CoatPhotoSheet { .. } => Some(t.coat_s),
        Operation::ExposePhotoSheet { duration_s, .. } => {
            checked(*duration_s).map(|d| t.expose_overhead_s + d)
        }
        Operation::ImmersePhotoSheet { duration_s, .. } => {
            checked(*duration_s).map(|d| t.immerse_overhead_s + d)
        }
        Operation::ReadPhotoDensity { .. } | Operation::ReadMirror { .. } => Some(t.read_s),
        Operation::WeighPhotoSheet { .. } => Some(t.read_s),
        Operation::MakeSilverMirror { duration_s, .. } => {
            checked(*duration_s).map(|d| t.mirror_overhead_s + d)
        }
        Operation::RecoverSilverWithIron { duration_s, .. } => {
            checked(*duration_s).map(|d| t.recover_overhead_s + d)
        }
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = PHOTO_SOURCE.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("ADV1c-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// A stock solution of total mass `total_kg` with `mol_per_kg` of each solute per kg of water.
pub(crate) fn stock(
    solutes: &[(Sp, f64)],
    total_kg: f64,
    e: &ElementTable,
) -> Result<Lot, LabError> {
    let solute_kg_per_kg_water: f64 = {
        let mut m = 0.0;
        for (s, n) in solutes {
            m += n * s.kg_per_mol(e).map_err(core)?;
        }
        m
    };
    let water_kg = total_kg / (1.0 + solute_kg_per_kg_water);
    let inv = process::solution(solutes, water_kg, e).map_err(core)?;
    Ok(inv.lot(SOLUTION, ""))
}

/// The ledger material of a lot of this bench by what is in it.
fn material_of(inv: &Inv) -> &'static str {
    if inv.get(Sp::AgNh3Two) > 0.0 {
        AMMONIACAL_SILVER
    } else if inv.get(Sp::Ag) > 0.0 && inv.get(Sp::Water) > 0.0 {
        SILVER_SLUDGE
    } else if inv.get(Sp::Iron) > 0.0 && inv.get(Sp::Water) <= 0.0 {
        IRON_WIRE
    } else if inv.get(Sp::Ag) > 0.0 && inv.0.keys().all(|s| *s == Sp::Ag) {
        SILVER_MATERIAL
    } else if inv.get(Sp::AgPlus) > 0.0 && inv.get(Sp::No3) > 0.0 {
        SILVER_NITRATE_SOLUTION
    } else if inv.get(Sp::Hno3) > 0.0 && inv.0.keys().all(|s| matches!(s, Sp::Hno3 | Sp::Water)) {
        NITRIC_ACID_MATERIAL
    } else if inv.0.keys().all(|s| *s == Sp::Water) {
        WATER_MATERIAL
    } else {
        SOLUTION
    }
}

/// True for a lot this bench made (so a look at it uses the bench's own view).
pub fn is_photo_lot(lot: &Lot) -> bool {
    matches!(
        lot.material.as_str(),
        SOLUTION | SILVER_NITRATE_SOLUTION | AMMONIACAL_SILVER | SILVER_SLUDGE
    )
}

/// The bench: water, salt, copperas (ferrous sulphate), thiosulphate, ammonia, lye, formaldehyde,
/// invert sugar, nitric acid, silver and iron, with a densitometer and a reflectometer.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(core)?;
    let b = p.bench;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    let one = |s: Sp, n: f64| Inv(BTreeMap::from([(s, n)]));
    let mut put = |id: &str, lot: Lot| {
        bench.lots.insert(id.into(), lot);
    };
    let mut water = Inv::default();
    water.add(
        Sp::Water,
        b.water_kg / Sp::Water.kg_per_mol(e).map_err(core)?,
    );
    put(WATER, water.lot(WATER_MATERIAL, ""));
    put(
        SALT,
        stock(
            &[
                (Sp::NaPlus, b.salt_mol_per_kg),
                (Sp::ClMinus, b.salt_mol_per_kg),
            ],
            b.salt_solution_kg,
            e,
        )?,
    );
    put(
        COPPERAS,
        stock(
            &[
                (Sp::Fe2, b.copperas_mol_per_kg),
                (Sp::So4, b.copperas_mol_per_kg),
            ],
            b.copperas_solution_kg,
            e,
        )?,
    );
    put(
        THIOSULFATE,
        stock(
            &[
                (Sp::NaPlus, 2.0 * b.thiosulfate_mol_per_kg),
                (Sp::S2O3, b.thiosulfate_mol_per_kg),
            ],
            b.thiosulfate_solution_kg,
            e,
        )?,
    );
    put(
        AMMONIA,
        stock(&[(Sp::Nh3, b.ammonia_mol_per_kg)], b.ammonia_solution_kg, e)?,
    );
    put(
        LYE,
        stock(
            &[
                (Sp::NaPlus, b.lye_mol_per_kg),
                (Sp::OhMinus, b.lye_mol_per_kg),
            ],
            b.lye_solution_kg,
            e,
        )?,
    );
    put(
        FORMALDEHYDE,
        stock(
            &[(Sp::Formaldehyde, b.formaldehyde_mol_per_kg)],
            b.formaldehyde_solution_kg,
            e,
        )?,
    );
    put(
        SUGAR,
        stock(&[(Sp::Sugar, b.sugar_mol_per_kg)], b.sugar_solution_kg, e)?,
    );
    // Nitric acid of the stated mass fraction.
    let hno3_kg = b.nitric_acid_kg * b.nitric_acid_mass_fraction;
    let mut acid = Inv::default();
    acid.add(Sp::Hno3, hno3_kg / Sp::Hno3.kg_per_mol(e).map_err(core)?);
    acid.add(
        Sp::Water,
        (b.nitric_acid_kg - hno3_kg) / Sp::Water.kg_per_mol(e).map_err(core)?,
    );
    put(NITRIC_ACID, acid.lot(NITRIC_ACID_MATERIAL, ""));
    put(
        SILVER,
        one(Sp::Ag, b.silver_kg / Sp::Ag.kg_per_mol(e).map_err(core)?).lot(SILVER_MATERIAL, ""),
    );
    put(
        IRON,
        one(Sp::Iron, b.iron_kg / Sp::Iron.kg_per_mol(e).map_err(core)?).lot(IRON_WIRE, ""),
    );
    let instrument = |resolution, half| Instrument {
        kind: InstrumentKind::Photometer,
        resolution,
        random_half_width: half,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    bench.instruments.insert(
        DENSITOMETER.into(),
        instrument(b.assay_resolution, b.assay_half_width),
    );
    bench.instruments.insert(
        REFLECTOMETER.into(),
        instrument(b.reflectance_resolution, b.reflectance_half_width),
    );
    Ok(bench)
}

/// The ADV1c laboratory.
pub fn photo_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_photo(standard_bench()?, seed)
}

pub(crate) fn event(r: &mut StepResult, vessel: &str, e: PhotoEvent) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::Electro(ElectroObservation::PhotoEvent(e)),
    });
}

/// Look at the sheet in a slot (for the observation chain).
pub fn view_slot(sheet: &PhotoSheet, e: &ElementTable) -> Result<SheetView, LabError> {
    view::view_sheet(sheet, e).map_err(core)
}

pub fn view_photo_lot(lot: &Lot, e: &ElementTable) -> Result<Option<LiquidView>, LabError> {
    if !is_photo_lot(lot) {
        return Ok(None);
    }
    view::view_lot(lot, e).map_err(core)
}

/// Age of an ammoniacal silver lot at `now_s`, s.
fn standing_s(lot: &Lot, now_s: f64) -> Option<f64> {
    let t: f64 = lot.origin.strip_prefix(MADE_AT)?.parse().ok()?;
    Some(now_s - t)
}

impl Lab {
    /// ADV1c: the electrochemistry bench with the photographic bench's stocks.
    pub fn new_photo(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.photo_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-13-photo".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    pub(crate) fn photo(&self) -> Result<(), LabError> {
        if self.photo_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_photo for the photographic bench".into(),
            ))
        }
    }

    pub(crate) fn report_photo(&self, r: &mut StepResult, e: PhotoEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::Photo(
                Box::new(e),
            ))));
    }

    fn sheet_of<'a>(&self, b: &'a Bench, id: &str) -> Result<&'a PhotoSheet, LabError> {
        match b
            .electro_cells
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?
        {
            ElectroCellSlot::Photo(s) => Ok(s),
            _ => Err(LabError::Invalid(format!(
                "{id} is not a coated sheet or plate"
            ))),
        }
    }

    /// Warn when an ammoniacal silver lot has stood too long at `now_s`.
    fn check_standing(&self, lot: &Lot, vessel: &str, now_s: f64, r: &mut StepResult) {
        if lot.material == AMMONIACAL_SILVER
            && let (Some(age), Ok(p)) = (standing_s(lot, now_s), params())
            && age > p.mirror.standing_limit_s
        {
            event(r, vessel, PhotoEvent::AmmoniacalSilverStoodLong);
        }
    }

    pub(crate) fn mix_photo_solutions_op(
        &self,
        b: &mut Bench,
        parts: &[(String, f64)],
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        check_cell_or_lot_empty(b, into)?;
        if parts.is_empty() {
            return Err(LabError::Invalid(
                "a solution needs at least one part".into(),
            ));
        }
        let requests: Vec<(&str, f64)> = parts.iter().map(|(id, kg)| (id.as_str(), *kg)).collect();
        // Look at the ages before the portions are taken from their stocks.
        let now = b.elapsed_s;
        for (id, _) in &requests {
            if let Some(lot) = b.lots.get(*id) {
                let lot = lot.clone();
                self.check_standing(&lot, id, now, r);
            }
        }
        let taken = take_lot_portions(self, b, &requests)?;
        let elements = &self.chemistry.elements;
        let mut inv = Inv::default();
        let mut oldest: Option<f64> = None;
        for lot in &taken {
            let bromide = self.dry_plate_mode && lot.material == BROMIDE_SALT;
            if !is_photo_lot(lot)
                && !bromide
                && !matches!(
                    lot.material.as_str(),
                    WATER_MATERIAL | NITRIC_ACID_MATERIAL | SILVER_MATERIAL
                )
            {
                return Err(LabError::Invalid(
                    "not a stock of the photographic bench".into(),
                ));
            }
            if let Some(age) = standing_s(lot, now) {
                oldest = Some(oldest.map_or(age, |a: f64| a.max(age)));
            }
            inv.merge(&Inv::from_lot(lot).map_err(core)?);
        }
        let p = params().map_err(core)?;
        process::settle(&mut inv, elements, p).map_err(core)?;
        let material = material_of(&inv);
        let origin = if material == AMMONIACAL_SILVER {
            // The silver ammonia complex ages from the earliest moment it stood.
            let t0 = now - oldest.unwrap_or(0.0);
            format!("{MADE_AT}{t0}")
        } else {
            String::new()
        };
        let lot = inv.lot(material, &origin);
        lot.validate(elements).map_err(core)?;
        let mass = lot.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), lot);
        let duration_s = p.timing.prepare_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_photo(r, PhotoEvaluation::Mix { duration_s });
        Ok(())
    }

    pub(crate) fn dissolve_silver_op(
        &self,
        b: &mut Bench,
        silver: (&str, f64),
        acid: (&str, f64),
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        check_cell_or_lot_empty(b, into)?;
        let taken = take_lot_portions(self, b, &[silver, acid])?;
        if taken[0].material != SILVER_MATERIAL || taken[1].material != NITRIC_ACID_MATERIAL {
            return Err(LabError::Invalid("silver goes into nitric acid".into()));
        }
        let elements = &self.chemistry.elements;
        let ag = Inv::from_lot(&taken[0]).map_err(core)?;
        let acid_inv = Inv::from_lot(&taken[1]).map_err(core)?;
        let (sol, gas, report) =
            process::dissolve_silver(ag.get(Sp::Ag), &acid_inv, elements).map_err(core)?;
        let lot = sol.lot(material_of(&sol), "");
        let mass = lot.mass_kg(elements).map_err(core)?;
        b.lots.insert(into.into(), lot);
        let duration_s = params().map_err(core)?.timing.dissolve_s;
        self.advance(b, duration_s)?;
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        self.report_photo(
            r,
            PhotoEvaluation::Dissolve {
                report,
                gas_mol: gas,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn coat_photo_sheet_op(
        &self,
        b: &mut Bench,
        id: &str,
        substrate: Substrate,
        salt: (&str, f64),
        silver: (&str, f64),
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        check_cell_or_lot_empty(b, id)?;
        let taken = take_lot_portions(self, b, &[salt, silver])?;
        let elements = &self.chemistry.elements;
        let salt_inv = Inv::from_lot(&taken[0]).map_err(core)?;
        let silver_inv = Inv::from_lot(&taken[1]).map_err(core)?;
        let (sheet, report) =
            PhotoSheet::coat(substrate, &salt_inv, &silver_inv, elements).map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Photo(Box::new(sheet)));
        let duration_s = params().map_err(core)?.timing.coat_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        for (_, kg) in [salt, silver] {
            reading(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        self.report_photo(r, PhotoEvaluation::Coat { report, duration_s });
        Ok(())
    }

    pub(crate) fn expose_photo_sheet_op(
        &self,
        b: &mut Bench,
        id: &str,
        light: LightSource,
        duration_s: f64,
        wedge: bool,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.photo()?;
        let mut sheet = self.sheet_of(b, id)?.clone();
        let report = sheet.expose(light, duration_s, wedge).map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Photo(Box::new(sheet)));
        let total_s = params().map_err(core)?.timing.expose_overhead_s + duration_s;
        self.advance(b, total_s)?;
        self.report_photo(
            r,
            PhotoEvaluation::Expose {
                report,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn immerse_photo_sheet_op(
        &self,
        b: &mut Bench,
        id: &str,
        bath_id: &str,
        duration_s: f64,
        temperature_k: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        let mut sheet = self.sheet_of(b, id)?.clone();
        let lot = b
            .lots
            .get(bath_id)
            .ok_or_else(|| LabError::MissingVessel(bath_id.into()))?
            .clone();
        if !is_photo_lot(&lot) && lot.material != WATER_MATERIAL {
            return Err(LabError::Invalid(
                "not a bath of the photographic bench".into(),
            ));
        }
        let elements = &self.chemistry.elements;
        let mut bath = Inv::from_lot(&lot).map_err(core)?;
        let report = sheet
            .immerse(&mut bath, duration_s, temperature_k, elements)
            .map_err(core)?;
        let origin = lot.origin.clone();
        let material = material_of(&bath);
        b.lots.insert(bath_id.into(), bath.lot(material, &origin));
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Photo(Box::new(sheet)));
        let total_s = params().map_err(core)?.timing.immerse_overhead_s + duration_s;
        self.advance(b, total_s)?;
        reading(b, temperature_k, Unit::Kelvin, id, THERMOMETER, r, rng)?;
        self.report_photo(
            r,
            PhotoEvaluation::Immerse {
                report,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn read_photo_density_op(
        &self,
        b: &mut Bench,
        id: &str,
        zone: usize,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        let sheet = self.sheet_of(b, id)?;
        if zone >= sheet.zones.len() {
            return Err(LabError::Invalid("the sheet has no such step".into()));
        }
        let p = params().map_err(core)?;
        let truth = sheet
            .zone_density(zone, &self.chemistry.elements, p)
            .map_err(core)?;
        let duration_s = p.timing.read_s;
        self.advance(b, duration_s)?;
        reading(b, truth, Unit::OpticalDensity, id, DENSITOMETER, r, rng)?;
        self.report_photo(
            r,
            PhotoEvaluation::Density {
                density: truth,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn weigh_photo_sheet_op(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        let sheet = self.sheet_of(b, id)?;
        let p = params().map_err(core)?;
        let mass = sheet.mass_kg(&self.chemistry.elements, p).map_err(core)?;
        let silver_mol = sheet.total().get(Sp::Ag);
        let duration_s = p.timing.read_s;
        self.advance(b, duration_s)?;
        reading(b, mass, Unit::Kilogram, id, BALANCE, r, rng)?;
        self.report_photo(r, PhotoEvaluation::Weigh { silver_mol });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn make_silver_mirror_op(
        &self,
        b: &mut Bench,
        plate_id: &str,
        liquid_id: &str,
        reducer: Reducer,
        duration_s: f64,
        temperature_k: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        check_cell_or_lot_empty(b, plate_id)?;
        let lot = b
            .lots
            .get(liquid_id)
            .ok_or_else(|| LabError::MissingVessel(liquid_id.into()))?
            .clone();
        if lot.material != AMMONIACAL_SILVER {
            return Err(LabError::Invalid(
                "the mirror needs an ammoniacal silver solution".into(),
            ));
        }
        self.check_standing(&lot, liquid_id, b.elapsed_s, r);
        let elements = &self.chemistry.elements;
        let p = params().map_err(core)?;
        let mut liquid = Inv::from_lot(&lot).map_err(core)?;
        let mut plate = PhotoSheet::plate(p);
        let report = chemifacta_core::photo::silver_mirror(
            &mut plate,
            &mut liquid,
            reducer,
            duration_s,
            temperature_k,
            elements,
        )
        .map_err(core)?;
        let material = material_of(&liquid);
        b.lots
            .insert(liquid_id.into(), liquid.lot(material, &lot.origin));
        b.electro_cells
            .insert(plate_id.into(), ElectroCellSlot::Photo(Box::new(plate)));
        let total_s = p.timing.mirror_overhead_s + duration_s;
        self.advance(b, total_s)?;
        reading(
            b,
            temperature_k,
            Unit::Kelvin,
            plate_id,
            THERMOMETER,
            r,
            rng,
        )?;
        if report.sludge_mol > 0.0 {
            event(r, liquid_id, PhotoEvent::SludgeInLiquid);
        }
        self.report_photo(
            r,
            PhotoEvaluation::Mirror {
                report,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn read_mirror_op(
        &self,
        b: &mut Bench,
        id: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        let sheet = self.sheet_of(b, id)?;
        if sheet.substrate != Substrate::Glass || sheet.zones.len() != 1 {
            return Err(LabError::Invalid(
                "a mirror is read on a single glass plate".into(),
            ));
        }
        let p = params().map_err(core)?;
        let t_nm = thickness_nm(sheet, &self.chemistry.elements).map_err(core)?;
        let (t, refl) = chemifacta_core::photo::chem::film_optics(t_nm, p);
        let duration_s = p.timing.read_s;
        self.advance(b, duration_s)?;
        reading(b, t, Unit::Fraction, id, REFLECTOMETER, r, rng)?;
        reading(b, refl, Unit::Fraction, id, REFLECTOMETER, r, rng)?;
        self.report_photo(
            r,
            PhotoEvaluation::ReadMirror {
                thickness_nm: t_nm,
                transmittance: t,
                reflectance: refl,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn recover_silver_op(
        &self,
        b: &mut Bench,
        bath_id: &str,
        iron: (&str, f64),
        duration_s: f64,
        temperature_k: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.photo()?;
        let lot = b
            .lots
            .get(bath_id)
            .ok_or_else(|| LabError::MissingVessel(bath_id.into()))?
            .clone();
        if !is_photo_lot(&lot) {
            return Err(LabError::Invalid(
                "not a bath of the photographic bench".into(),
            ));
        }
        let taken = take_lot_portions(self, b, &[iron])?;
        if taken[0].material != IRON_WIRE {
            return Err(LabError::Invalid("silver is taken out with iron".into()));
        }
        let elements = &self.chemistry.elements;
        let mut bath = Inv::from_lot(&lot).map_err(core)?;
        let mut fe = Inv::from_lot(&taken[0]).map_err(core)?.get(Sp::Iron) + bath.get(Sp::Iron);
        let report =
            process::recover_silver(&mut bath, &mut fe, duration_s, temperature_k, elements)
                .map_err(core)?;
        bath.set(Sp::Iron, fe);
        let material = material_of(&bath);
        b.lots
            .insert(bath_id.into(), bath.lot(material, &lot.origin));
        let total_s = params().map_err(core)?.timing.recover_overhead_s + duration_s;
        self.advance(b, total_s)?;
        reading(b, iron.1, Unit::Kilogram, bath_id, BALANCE, r, rng)?;
        reading(b, temperature_k, Unit::Kelvin, bath_id, THERMOMETER, r, rng)?;
        self.report_photo(
            r,
            PhotoEvaluation::Recover {
                report,
                duration_s: total_s,
            },
        );
        Ok(())
    }
}

/// The materials the lots of this bench carry, for the research crate.
pub const MATERIALS: [&str; 7] = [
    SOLUTION,
    SILVER_NITRATE_SOLUTION,
    AMMONIACAL_SILVER,
    SILVER_SLUDGE,
    IRON_WIRE,
    SILVER_MATERIAL,
    NITRIC_ACID_MATERIAL,
];
