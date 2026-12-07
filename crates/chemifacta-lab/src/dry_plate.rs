//! ADV1f-3 the dry-plate bench: the ADV1c photographic bench with the means to make its own
//! bromide and a gelatin dry plate.
//! - bromine from bittern with chlorine and steam onto iron (`StripBromine`), potassium bromide
//!   from the iron liquor with potash (`MakePotassiumBromide`), its analysis (`AssayBromideSalt`);
//! - silver bromide emulsion in gelatin (`MakeEmulsion`), ripening (`RipenEmulsion`), washing
//!   (`WashEmulsion`) and pouring a plate (`CoatDryPlate`).
//!
//! The developer is mixed, and the plate exposed, developed, fixed and read, with the ADV1c
//! operations. The bromide of the bittern enters from outside the ledger of salts when the
//! bittern is used (`PhotoEvaluation::Strip`). The bench is separate from `Lab::new_photo`, so
//! the records of that bench replay as they were.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::lot::{Component, Lot},
    photo::{
        PhotoSheet,
        bromine::{self},
        dry_params::{DRY_PLATE_SOURCE, dry_params},
        emulsion::Emulsion,
        species::{
            BITTERN, BROMIDE_SALT, CHLORINE as CHLORINE_MATERIAL, FERROUS_BROMIDE_LIQUOR,
            GELATIN as GELATIN_MATERIAL, IRON_CARBONATE, IRON_WIRE, Inv, POTASH as POTASH_MATERIAL,
            SILVER_NITRATE_SOLUTION, SOLUTION, SPENT_BITTERN, Sp, WATER_MATERIAL,
        },
    },
};

use crate::{
    Lab, LabError,
    electro::{
        BALANCE, ElectroCellSlot, check_cell_or_lot_empty, core, reading, take_lot_portions,
    },
    model::*,
    photo::{self, PhotoEvaluation, PhotoEvent},
};

/// Manifest tag of the ADV1f-3 bench (replay selects it before the ADV1c tag).
pub const MODEL_TAG: &str = "ADV1f3-dry-plate-USGS-B2131-EB11";

// Stocks and instruments beside those of the ADV1c bench.
pub const BITTERN_STOCK: &str = "dp-bittern";
pub const CHLORINE_STOCK: &str = "dp-chlorine";
pub const POTASH_STOCK: &str = "dp-potash";
pub const OXALATE_STOCK: &str = "dp-oxalate";
pub const GELATIN_STOCK: &str = "dp-gelatin";
pub const BROMINE_ASSAY: &str = "dp-bromine-assay";
pub const CHLORINE_ASSAY: &str = "dp-chlorine-assay";

pub(crate) fn data_fingerprint() -> String {
    let hash = DRY_PLATE_SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ADV1f3-data-fnv1a64:{hash:016x}")
}

/// Time an ADV1f-3 operation needs, s. `None` for other operations (the ADV1c operations keep
/// `photo::operation_seconds`).
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let p = dry_params().ok()?;
    let t = &p.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::StripBromine { .. } => Some(t.strip_s),
        Operation::MakePotassiumBromide { .. } => Some(t.salt_s),
        Operation::AssayBromideSalt { .. } => Some(t.assay_s),
        Operation::MakeEmulsion { .. } => Some(t.emulsify_s),
        Operation::RipenEmulsion { duration_s, .. } => {
            checked(*duration_s).map(|d| t.ripen_overhead_s + d)
        }
        Operation::WashEmulsion { duration_s, .. } => {
            checked(*duration_s).map(|d| t.wash_overhead_s + d)
        }
        Operation::CoatDryPlate { .. } => Some(t.coat_overhead_s + p.plate.dry_s),
        _ => None,
    }
}

/// The ADV1c bench with bittern, chlorine, potash, potassium oxalate and gelatin, and the
/// analysis of the bromide.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = ElementTable::builtin().map_err(|e| LabError::Chemistry(e.to_string()))?;
    let p = dry_params().map_err(core)?;
    let b = p.bench;
    let mut bench = photo::standard_bench()?;
    let mut bittern = photo::stock(
        &[
            (Sp::MgTwo, b.bittern_mgcl2 + b.bittern_mgso4),
            (Sp::So4, b.bittern_mgso4),
            (Sp::NaPlus, b.bittern_nacl),
            (Sp::KPlus, b.bittern_kcl),
            (
                Sp::ClMinus,
                2.0 * b.bittern_mgcl2 + b.bittern_nacl + b.bittern_kcl,
            ),
        ],
        b.bittern_kg,
        &e,
    )?;
    bittern.material = BITTERN.into();
    bench.lots.insert(BITTERN_STOCK.into(), bittern);
    let chlorine_mol = b.chlorine_kg / Sp::Chlorine.kg_per_mol(&e).map_err(core)?;
    bench.lots.insert(
        CHLORINE_STOCK.into(),
        Inv(BTreeMap::from([(Sp::Chlorine, chlorine_mol)])).lot(CHLORINE_MATERIAL, ""),
    );
    let mut potash = photo::stock(
        &[
            (Sp::KPlus, 2.0 * b.potash_mol_per_kg),
            (Sp::Co3, b.potash_mol_per_kg),
        ],
        b.potash_solution_kg,
        &e,
    )?;
    potash.material = POTASH_MATERIAL.into();
    bench.lots.insert(POTASH_STOCK.into(), potash);
    bench.lots.insert(
        OXALATE_STOCK.into(),
        photo::stock(
            &[
                (Sp::KPlus, 2.0 * b.oxalate_mol_per_kg),
                (Sp::Oxalate, b.oxalate_mol_per_kg),
            ],
            b.oxalate_solution_kg,
            &e,
        )?,
    );
    bench.lots.insert(
        GELATIN_STOCK.into(),
        Lot::new(
            GELATIN_MATERIAL,
            "",
            vec![Component::Unresolved {
                record: GELATIN_MATERIAL.into(),
                mass_kg: b.gelatin_kg,
            }],
        ),
    );
    let a = p.assay;
    for id in [BROMINE_ASSAY, CHLORINE_ASSAY] {
        bench.instruments.insert(
            id.into(),
            Instrument {
                kind: InstrumentKind::Volume,
                resolution: a.fraction_resolution,
                random_half_width: a.fraction_half_width,
                systematic_bias: 0.0,
                calibration: Calibration::Calibrated,
                uncalibrated_bias: 0.0,
            },
        );
    }
    Ok(bench)
}

/// The ADV1f-3 laboratory.
pub fn dry_plate_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_dry_plate(standard_bench()?, seed)
}

/// A lot of the bench of the wanted material, as amounts.
fn amounts(lot: &Lot, material: &str, refusal: &str) -> Result<Inv, LabError> {
    if lot.material != material {
        return Err(LabError::Invalid(refusal.into()));
    }
    Inv::from_lot(lot).map_err(core)
}

impl Lab {
    /// ADV1f-3: the photographic bench with the bromine tower and the emulsion.
    pub fn new_dry_plate(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_photo(bench, seed)?;
        lab.dry_plate_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-15-dry-plate".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    /// Whether this bench has the bromine tower and the emulsion (ADV1f-3).
    pub fn has_dry_plate_work(&self) -> bool {
        self.dry_plate_mode
    }

    /// ADV1f-3S: a photographic bench of ADV1c gains the dry-plate supplies and analyses. What
    /// stands on it, and its clock, carry over; its record so far stays the ADV1c bench's own.
    pub fn with_dry_plate_work(&self, seed: u64) -> Result<Self, LabError> {
        if !self.photo_mode || self.dry_plate_mode {
            return Err(LabError::Invalid(
                "only the photographic bench takes the dry-plate supplies".into(),
            ));
        }
        let fresh = standard_bench()?;
        let mut bench = self.state.clone();
        for id in [
            BITTERN_STOCK,
            CHLORINE_STOCK,
            POTASH_STOCK,
            OXALATE_STOCK,
            GELATIN_STOCK,
        ] {
            check_cell_or_lot_empty(&bench, id)?;
            if let Some(lot) = fresh.lots.get(id) {
                bench.lots.insert(id.into(), lot.clone());
            }
        }
        for id in [BROMINE_ASSAY, CHLORINE_ASSAY] {
            if let Some(instrument) = fresh.instruments.get(id) {
                bench.instruments.insert(id.into(), instrument.clone());
            }
        }
        Self::new_dry_plate(bench, seed)
    }

    fn dry_plate(&self) -> Result<(), LabError> {
        if self.dry_plate_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_dry_plate for the dry-plate bench".into(),
            ))
        }
    }

    fn emulsion_of(&self, b: &Bench, id: &str) -> Result<Emulsion, LabError> {
        match b
            .electro_cells
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?
        {
            ElectroCellSlot::Emulsion(e) => Ok((**e).clone()),
            _ => Err(LabError::Invalid(format!("{id} is not an emulsion"))),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn strip_bromine_op(
        &self,
        b: &mut Bench,
        bittern: (&str, f64),
        chlorine: (&str, f64),
        steam: (&str, f64),
        iron: (&str, f64),
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dry_plate()?;
        let (spent_id, liquor_id) = (format!("{into}-spent"), format!("{into}-liquor"));
        check_cell_or_lot_empty(b, &spent_id)?;
        check_cell_or_lot_empty(b, &liquor_id)?;
        let taken = take_lot_portions(self, b, &[bittern, chlorine, steam, iron])?;
        let bit = amounts(&taken[0], BITTERN, "the tower takes fresh bittern")?;
        let cl = amounts(&taken[1], CHLORINE_MATERIAL, "chlorine drives out bromine")?;
        let water = amounts(&taken[2], WATER_MATERIAL, "the steam is raised from water")?;
        let fe = amounts(&taken[3], IRON_WIRE, "the vapour is taken up on iron")?;
        let elements = &self.chemistry.elements;
        let (spent, liquor, report) = bromine::strip(
            &bit,
            cl.get(Sp::Chlorine),
            &water,
            fe.get(Sp::Iron),
            elements,
        )
        .map_err(core)?;
        let spent = spent.lot(SPENT_BITTERN, "");
        let liquor = liquor.lot(FERROUS_BROMIDE_LIQUOR, "");
        let mass = liquor.mass_kg(elements).map_err(core)?;
        b.lots.insert(spent_id, spent);
        b.lots.insert(liquor_id.clone(), liquor);
        let duration_s = dry_params().map_err(core)?.timing.strip_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, mass, Unit::Kilogram, &liquor_id, BALANCE, r, rng)?;
        self.report_photo(r, PhotoEvaluation::Strip { report, duration_s });
        Ok(())
    }

    pub(crate) fn make_potassium_bromide_op(
        &self,
        b: &mut Bench,
        liquor: &str,
        potash: &str,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dry_plate()?;
        let (salt_id, residue_id) = (format!("{into}-salt"), format!("{into}-residue"));
        check_cell_or_lot_empty(b, &salt_id)?;
        check_cell_or_lot_empty(b, &residue_id)?;
        let lot = |id: &str| {
            b.lots
                .get(id)
                .cloned()
                .ok_or_else(|| LabError::MissingVessel(id.into()))
        };
        let liq = amounts(
            &lot(liquor)?,
            FERROUS_BROMIDE_LIQUOR,
            "the salt is made from the iron liquor",
        )?;
        let mut stock = amounts(
            &lot(potash)?,
            POTASH_MATERIAL,
            "the iron is thrown down with potash",
        )?;
        let (salt, residue, report) = bromine::potassium_bromide(&liq, &mut stock).map_err(core)?;
        let elements = &self.chemistry.elements;
        let salt = salt.lot(BROMIDE_SALT, "");
        let mass = salt.mass_kg(elements).map_err(core)?;
        b.lots.remove(liquor);
        if stock.is_empty() {
            b.lots.remove(potash);
        } else {
            b.lots.insert(potash.into(), stock.lot(POTASH_MATERIAL, ""));
        }
        b.lots.insert(salt_id.clone(), salt);
        b.lots.insert(residue_id, residue.lot(IRON_CARBONATE, ""));
        let duration_s = dry_params().map_err(core)?.timing.salt_s;
        self.advance(b, duration_s)?;
        reading(b, mass, Unit::Kilogram, &salt_id, BALANCE, r, rng)?;
        self.report_photo(r, PhotoEvaluation::BromideSalt { report, duration_s });
        Ok(())
    }

    pub(crate) fn assay_bromide_salt_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dry_plate()?;
        let p = dry_params().map_err(core)?;
        let a = p.assay;
        if !(sample_kg.is_finite()
            && (a.minimum_sample_kg..=a.maximum_sample_kg).contains(&sample_kg))
        {
            return Err(LabError::Invalid(
                "sample outside the 0.1-5 g of the bromide analysis".into(),
            ));
        }
        if b.lots.get(lot).is_none_or(|l| l.material != BROMIDE_SALT) {
            return Err(LabError::Invalid(
                "only the bromide salt is analysed".into(),
            ));
        }
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let elements = &self.chemistry.elements;
        let sample = Inv::from_lot(&taken[0]).map_err(core)?;
        let mass = taken[0].mass_kg(elements).map_err(core)?;
        let share = |s: Sp, mol: f64| -> Result<f64, LabError> {
            Ok(mol * s.kg_per_mol(elements).map_err(core)? / mass)
        };
        let bromine = share(Sp::BrMinus, sample.get(Sp::KBr))?;
        let chlorine = share(Sp::ClMinus, sample.get(Sp::KCl))?;
        let drained_mol = taken[0]
            .element_mol(elements)
            .map_err(core)?
            .into_iter()
            .map(|(k, v)| (k, -v))
            .collect();
        let duration_s = p.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        reading(b, bromine, Unit::Fraction, lot, BROMINE_ASSAY, r, rng)?;
        reading(b, chlorine, Unit::Fraction, lot, CHLORINE_ASSAY, r, rng)?;
        self.report_photo(
            r,
            PhotoEvaluation::AssayBromide {
                bromine,
                chlorine,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn make_emulsion_op(
        &self,
        b: &mut Bench,
        gelatin: (&str, f64),
        bromide: (&str, f64),
        silver: (&str, f64),
        water: (&str, f64),
        temperature_k: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dry_plate()?;
        check_cell_or_lot_empty(b, into)?;
        let taken = take_lot_portions(self, b, &[gelatin, bromide, silver, water])?;
        if taken[0].material != GELATIN_MATERIAL {
            return Err(LabError::Invalid("the emulsion is made in gelatin".into()));
        }
        let elements = &self.chemistry.elements;
        let gelatin_kg = taken[0].mass_kg(elements).map_err(core)?;
        let salt = amounts(&taken[1], BROMIDE_SALT, "the bromide is potassium bromide")?;
        let nitrate = amounts(
            &taken[2],
            SILVER_NITRATE_SOLUTION,
            "the silver is silver nitrate solution",
        )?;
        let water = amounts(&taken[3], WATER_MATERIAL, "the gelatin is swollen in water")?;
        let (emulsion, report) =
            Emulsion::make(gelatin_kg, &salt, &nitrate, &water, temperature_k, elements)
                .map_err(core)?;
        let mass = emulsion.mass_kg(elements).map_err(core)?;
        b.electro_cells
            .insert(into.into(), ElectroCellSlot::Emulsion(Box::new(emulsion)));
        let duration_s = dry_params().map_err(core)?.timing.emulsify_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, mass, Unit::Kilogram, into, BALANCE, r, rng)?;
        reading(
            b,
            temperature_k,
            Unit::Kelvin,
            into,
            photo::THERMOMETER_ID,
            r,
            rng,
        )?;
        self.report_photo(r, PhotoEvaluation::Emulsify { report, duration_s });
        Ok(())
    }

    pub(crate) fn ripen_emulsion_op(
        &self,
        b: &mut Bench,
        id: &str,
        temperature_k: f64,
        duration_s: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dry_plate()?;
        let mut emulsion = self.emulsion_of(b, id)?;
        let report = emulsion.ripen(temperature_k, duration_s).map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Emulsion(Box::new(emulsion)));
        let total_s = dry_params().map_err(core)?.timing.ripen_overhead_s + duration_s;
        self.advance(b, total_s)?;
        reading(
            b,
            temperature_k,
            Unit::Kelvin,
            id,
            photo::THERMOMETER_ID,
            r,
            rng,
        )?;
        self.report_photo(
            r,
            PhotoEvaluation::Ripen {
                report,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn wash_emulsion_op(
        &self,
        b: &mut Bench,
        id: &str,
        water: (&str, f64),
        duration_s: f64,
        into: &str,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        self.dry_plate()?;
        check_cell_or_lot_empty(b, into)?;
        let mut emulsion = self.emulsion_of(b, id)?;
        let taken = take_lot_portions(self, b, &[water])?;
        let water = amounts(&taken[0], WATER_MATERIAL, "the jelly is washed in water")?;
        let (washings, report) = emulsion
            .wash(&water, duration_s, &self.chemistry.elements)
            .map_err(core)?;
        b.electro_cells
            .insert(id.into(), ElectroCellSlot::Emulsion(Box::new(emulsion)));
        b.lots.insert(into.into(), washings.lot(SOLUTION, ""));
        let total_s = dry_params().map_err(core)?.timing.wash_overhead_s + duration_s;
        self.advance(b, total_s)?;
        self.report_photo(
            r,
            PhotoEvaluation::WashEmulsion {
                report,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn coat_dry_plate_op(
        &self,
        b: &mut Bench,
        plate: &str,
        emulsion: (&str, f64),
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.dry_plate()?;
        check_cell_or_lot_empty(b, plate)?;
        let (id, kg) = emulsion;
        let mut batch = self.emulsion_of(b, id)?;
        let elements = &self.chemistry.elements;
        let part = batch.take(kg, elements).map_err(core)?;
        let (sheet, report) = PhotoSheet::coat_dry_plate(&part, elements).map_err(core)?;
        let crystals = sheet.layer.as_ref().is_some_and(|l| l.crystals);
        if batch.mass_kg(elements).map_err(core)? <= 1e-12 {
            b.electro_cells.remove(id);
        } else {
            b.electro_cells
                .insert(id.into(), ElectroCellSlot::Emulsion(Box::new(batch)));
        }
        b.electro_cells
            .insert(plate.into(), ElectroCellSlot::Photo(Box::new(sheet)));
        let p = dry_params().map_err(core)?;
        let duration_s = p.timing.coat_overhead_s + p.plate.dry_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, kg, Unit::Kilogram, plate, BALANCE, r, rng)?;
        if crystals {
            photo::event(r, plate, PhotoEvent::CrystalsOnPlate);
        }
        self.report_photo(r, PhotoEvaluation::CoatPlate { report, duration_s });
        Ok(())
    }
}
