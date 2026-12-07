//! ELEC4e the bench of the aluminium cell's materials:
//! - calcine a coke (`CalcineCoke`), knead it with pitch (`MixAnodePaste`), bake the block
//!   (`BakeAnode`) and analyse a coke or a block (`AssayAnodeCarbon`);
//! - make hydrofluoric acid from fluorspar and sulphuric acid (`MakeHydrofluoricAcid`),
//!   precipitate cryolite (`PrecipitateCryolite`), lead the hot gas over alumina
//!   (`FluorinateAlumina`) and analyse the products (`AssayFluorideSolid`,
//!   `AssayHydrofluoricAcid`).
//!
//! Every operation with hydrogen fluoride raises `Warning::HydrofluoricAcidHazard`, which the
//! player sees. Weighing and looking are the ELEC1b operations. Chemistry stays in
//! `chemifacta_core::{anode, fluoride}`; truths go into `Warning::Electro` (redacted by
//! `player_view`). Furnace gases and fumes go up the hood and washing water comes from the tap:
//! both are the operation's exchange with the surroundings.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    anode::{
        self,
        params::{ANODE_SOURCE, params as anode_params},
    },
    element::ElementTable,
    fluoride::{
        self,
        params::{FLUORIDE_SOURCE, params as fluoride_params},
        species::{Inv, Sp},
    },
    metallurgy::lot::{Component, Lot},
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        self, BALANCE, ElectroEvaluation, check_cell_or_lot_empty, reading, take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the ELEC4e bench (replay selects it).
pub const MODEL_TAG: &str = "ELEC4e-anode-fluoride-Allmand1912-Lunge1909-Richards1896-NBS";

// Stocks and instruments (opaque IDs; no UI strings).
pub const PETROLEUM_COKE_STOCK: &str = "potm-petroleum-coke";
pub const OVEN_COKE_STOCK: &str = "potm-oven-coke";
pub const PITCH_STOCK: &str = "potm-pitch";
pub const FLUORSPAR_STOCK: &str = "potm-fluorspar";
pub const SULFURIC_STOCK: &str = "potm-sulfuric-acid";
pub const WATER_STOCK: &str = "potm-water";
pub const ALUMINA_STOCK: &str = "potm-alumina";
pub const SODA_STOCK: &str = "potm-soda-ash";
pub const ASSAY_ASH: &str = "potm-assay-ash";
pub const ASSAY_SULFUR: &str = "potm-assay-sulfur";
pub const ASSAY_VOLATILE: &str = "potm-assay-volatile";
pub const ASSAY_CRYOLITE: &str = "potm-assay-cryolite";
pub const ASSAY_ALUMINIUM_FLUORIDE: &str = "potm-assay-aluminium-fluoride";
pub const ASSAY_ALUMINA: &str = "potm-assay-alumina";
pub const ASSAY_HYDROFLUORIC: &str = "potm-assay-hydrofluoric";

const WATER_MATERIAL: &str = "material.water";

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PotMaterialsEvaluation {
    Calcine {
        loss_fraction: f64,
        heat: anode::Heat,
        out_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Mix {
        duration_s: f64,
    },
    Bake {
        released: f64,
        heat: anode::Heat,
        out_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AssayCarbon {
        truth: anode::Assay,
        out_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Acid {
        report: Box<fluoride::GenerationReport>,
        strength: f64,
        out_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Cryolite {
        report: Box<fluoride::PrecipitationReport>,
        /// Wash water less the carbon dioxide and steam that left.
        exchange_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Fluorinate {
        report: Box<fluoride::FluorinationReport>,
        out_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AssayFluoride {
        truth: fluoride::SolidAssay,
        out_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
    AssayAcid {
        truth: f64,
        out_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

impl PotMaterialsEvaluation {
    /// Elements leaving the bench (negative) or entering it (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Calcine { out_mol, .. }
            | Self::Bake { out_mol, .. }
            | Self::AssayCarbon { out_mol, .. }
            | Self::Acid { out_mol, .. }
            | Self::Fluorinate { out_mol, .. }
            | Self::AssayFluoride { out_mol, .. }
            | Self::AssayAcid { out_mol, .. } => out_mol.clone(),
            Self::Cryolite { exchange_mol, .. } => exchange_mol.clone(),
            Self::Mix { .. } => BTreeMap::new(),
        }
    }
}

/// What a lot on this bench looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PotMaterialsView {
    Carbon(anode::AnodeAppearance),
    Fluoride(fluoride::FluorideAppearance),
}

pub fn view_lot(lot: &Lot) -> Option<PotMaterialsView> {
    anode::view_lot(lot)
        .map(PotMaterialsView::Carbon)
        .or_else(|| fluoride::view_lot(lot).map(PotMaterialsView::Fluoride))
}

/// Time an ELEC4e operation needs, s. `None` for other operations.
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let a = anode_params().ok()?.timing;
    let f = fluoride_params().ok()?;
    let with = |run: f64, handling: f64| (run.is_finite() && run >= 0.0).then_some(run + handling);
    match op {
        Operation::CalcineCoke { duration_s, .. } => with(*duration_s, a.calcine_handling_s),
        Operation::MixAnodePaste { .. } => Some(a.mix_s),
        Operation::BakeAnode { duration_s, .. } => with(*duration_s, a.bake_handling_s),
        Operation::AssayAnodeCarbon { .. } => Some(a.assay_s),
        Operation::MakeHydrofluoricAcid { duration_s, .. } => {
            with(*duration_s, f.timing.generate_handling_s)
        }
        Operation::PrecipitateCryolite { .. } => Some(f.timing.precipitate_s),
        // The retort runs first, at the works' setting, then the tube.
        Operation::FluorinateAlumina { duration_s, .. } => {
            with(*duration_s, f.works.generator_s + f.timing.tube_handling_s)
        }
        Operation::AssayFluorideSolid { .. } | Operation::AssayHydrofluoricAcid { .. } => {
            Some(f.timing.assay_s)
        }
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = ANODE_SOURCE
        .bytes()
        .chain(FLUORIDE_SOURCE.bytes())
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("ELEC4e-data-fnv1a64:{hash:016x}")
}

fn anode_model(e: anode::Error) -> LabError {
    match e {
        anode::Error::Input(m) | anode::Error::Range(m) => LabError::Invalid(m.to_owned()),
        anode::Error::Material => {
            LabError::Invalid("the process does not take this material".into())
        }
        anode::Error::Data(m) => LabError::Chemistry(m),
    }
}

fn model(e: fluoride::Error) -> LabError {
    match e {
        fluoride::Error::Input(m) | fluoride::Error::Range(m) => LabError::Invalid(m.to_owned()),
        fluoride::Error::Material => {
            LabError::Invalid("the process does not take this material".into())
        }
        fluoride::Error::Data(m) => LabError::Chemistry(m),
    }
}

fn chemistry(e: impl std::fmt::Display) -> LabError {
    LabError::Chemistry(e.to_string())
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

fn matrix(record: &str, kg: f64, fractions: &[(&str, f64)]) -> Component {
    Component::Matrix {
        record: record.into(),
        mass_kg: kg,
        mass_fractions: fractions.iter().map(|(k, x)| ((*k).into(), *x)).collect(),
    }
}

/// The bench's stocks (both cokes, pitch, fluorspar, strong sulphuric acid, water, calcined
/// alumina, soda ash) with the ELEC1b balance and the analyses.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let ap = anode_params().map_err(anode_model)?;
    let fp = fluoride_params().map_err(model)?;
    let c = ap.bench;
    let f = fp.bench;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    bench.lots.insert(
        PETROLEUM_COKE_STOCK.into(),
        Lot::new(
            anode::PETROLEUM_COKE,
            "",
            vec![matrix(
                anode::PETROLEUM_COKE,
                c.petroleum_coke_kg,
                &[
                    ("C", c.petroleum_coke_carbon),
                    ("H", c.petroleum_coke_hydrogen),
                ],
            )],
        ),
    );
    // The organic part of the oven coke is what is not ash.
    let organic = 1.0 - c.oven_coke_ash;
    let rest = organic - c.oven_coke_carbon - c.oven_coke_hydrogen - c.oven_coke_sulfur;
    if rest < -1e-9 {
        return Err(LabError::Chemistry("oven coke analysis exceeds 1".into()));
    }
    let mut coke = vec![matrix(
        anode::OVEN_COKE,
        c.oven_coke_kg * organic,
        &[
            ("C", (c.oven_coke_carbon + rest.max(0.0)) / organic),
            ("H", c.oven_coke_hydrogen / organic),
            ("S", c.oven_coke_sulfur / organic),
        ],
    )];
    let shares = [
        ("substance.quartz", "SiO2", c.ash_silica),
        ("substance.alumina", "Al2O3", c.ash_alumina),
        ("species.legacy_072", "Fe2O3", c.ash_iron_oxide),
        ("species.legacy_024", "CaO", c.ash_lime),
        ("substance.titania", "TiO2", c.ash_titania),
    ];
    let total: f64 = shares.iter().map(|x| x.2).sum();
    for (record, formula, percent) in shares {
        let kg = c.oven_coke_kg * c.oven_coke_ash * percent / total;
        coke.push(Component::Chemical {
            record: record.into(),
            formula: formula.into(),
            phase: "s".into(),
            mol: kg
                / chemifacta_core::metallurgy::lot::species_molar_mass_formula(formula, e)
                    .map_err(chemistry)?,
        });
    }
    bench
        .lots
        .insert(OVEN_COKE_STOCK.into(), Lot::new(anode::OVEN_COKE, "", coke));
    bench.lots.insert(
        PITCH_STOCK.into(),
        Lot::new(
            anode::PITCH,
            "",
            vec![matrix(
                anode::PITCH,
                c.pitch_kg,
                &[
                    ("C", c.pitch_carbon),
                    ("H", c.pitch_hydrogen),
                    ("O", c.pitch_oxygen),
                    ("N", c.pitch_nitrogen),
                    ("S", c.pitch_sulfur),
                ],
            )],
        ),
    );
    let of = |sp: Sp, kg: f64, material: &str| -> Result<Lot, LabError> {
        let mut inv = Inv::default();
        inv.add(sp, kg / sp.kg_per_mol(e).map_err(model)?);
        Ok(inv.lot(material, ""))
    };
    bench.lots.insert(
        FLUORSPAR_STOCK.into(),
        fluoride::fluorspar(f.fluorspar_kg, e).map_err(model)?,
    );
    bench.lots.insert(
        SULFURIC_STOCK.into(),
        fluoride::sulfuric_acid(f.sulfuric_acid_kg, f.sulfuric_acid_strength, e).map_err(model)?,
    );
    bench.lots.insert(
        WATER_STOCK.into(),
        of(Sp::Water, f.water_kg, WATER_MATERIAL)?,
    );
    bench.lots.insert(
        ALUMINA_STOCK.into(),
        of(Sp::Alumina, f.alumina_kg, fluoride::ALUMINA)?,
    );
    bench.lots.insert(
        SODA_STOCK.into(),
        of(Sp::SodaAsh, f.soda_ash_kg, "material.soda_ash")?,
    );
    let instrument = |resolution, half| Instrument {
        kind: InstrumentKind::Volume,
        resolution,
        random_half_width: half,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    for id in [ASSAY_ASH, ASSAY_SULFUR, ASSAY_VOLATILE] {
        bench.instruments.insert(
            id.into(),
            instrument(ap.assay.fraction_resolution, ap.assay.fraction_half_width),
        );
    }
    for id in [
        ASSAY_CRYOLITE,
        ASSAY_ALUMINIUM_FLUORIDE,
        ASSAY_ALUMINA,
        ASSAY_HYDROFLUORIC,
    ] {
        bench.instruments.insert(
            id.into(),
            instrument(fp.assay.fraction_resolution, fp.assay.fraction_half_width),
        );
    }
    Ok(bench)
}

/// The ELEC4e laboratory.
pub fn potmaterials_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_potmaterials(standard_bench()?, seed)
}

fn signed(lot: &Lot, e: &ElementTable, sign: f64) -> Result<BTreeMap<String, f64>, LabError> {
    Ok(lot
        .element_mol(e)
        .map_err(chemistry)?
        .into_iter()
        .map(|(k, v)| (k, sign * v))
        .collect())
}

fn also(into: &mut BTreeMap<String, f64>, more: BTreeMap<String, f64>) {
    for (k, v) in more {
        *into.entry(k).or_insert(0.0) += v;
    }
}

fn mass(lot: &Lot, e: &ElementTable) -> Result<f64, LabError> {
    lot.mass_kg(e).map_err(chemistry)
}

/// Two empty, different containers.
fn two_empty(b: &Bench, a: &str, c: &str) -> Result<(), LabError> {
    if a == c {
        return Err(LabError::Invalid("two products need two containers".into()));
    }
    check_cell_or_lot_empty(b, a)?;
    check_cell_or_lot_empty(b, c)
}

fn check_sample(sample_kg: f64) -> Result<(), LabError> {
    let a = fluoride_params().map_err(model)?.assay;
    if sample_kg.is_finite() && (a.minimum_sample_kg..=a.maximum_sample_kg).contains(&sample_kg) {
        Ok(())
    } else {
        Err(LabError::Invalid(
            "sample outside the 1-200 g of the analyses".into(),
        ))
    }
}

/// The whole of a container.
fn whole(lab: &Lab, b: &mut Bench, id: &str) -> Result<Lot, LabError> {
    let kg = mass(
        b.lots
            .get(id)
            .ok_or_else(|| LabError::MissingVessel(id.into()))?,
        &lab.chemistry.elements,
    )?;
    let mut taken = take_lot_portions(lab, b, &[(id, kg)])?;
    Ok(taken.remove(0))
}

/// Put a product down and weigh it (nothing is put down when nothing came).
fn put(
    lab: &Lab,
    b: &mut Bench,
    id: &str,
    lot: Lot,
    r: &mut StepResult,
    rng: &mut u64,
) -> Result<(), LabError> {
    let kg = mass(&lot, &lab.chemistry.elements)?;
    if kg > 0.0 {
        b.lots.insert(id.into(), lot);
        reading(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
    }
    Ok(())
}

fn hazard(r: &mut StepResult) {
    r.warnings.push(Warning::HydrofluoricAcidHazard);
}

impl Lab {
    /// ELEC4e: the bench of the cell's anodes and fluorides.
    pub fn new_potmaterials(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.potmaterials_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-22-potmaterials".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn potmaterials(&self) -> Result<(), LabError> {
        if self.potmaterials_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_potmaterials for anodes and fluorides".into(),
            ))
        }
    }

    fn report_potmaterials(&self, r: &mut StepResult, e: PotMaterialsEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::PotMaterials(
                Box::new(e),
            ))));
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn calcine_coke_op(
        &self,
        b: &mut Bench,
        lot: (&str, f64),
        temperature_k: f64,
        seconds: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        check_cell_or_lot_empty(b, into)?;
        let taken = take_lot_portions(self, b, &[lot])?;
        let e = &self.chemistry.elements;
        let c = anode::calcine(&taken[0], temperature_k, seconds, e).map_err(anode_model)?;
        let out_mol = signed(&c.gas, e, -1.0)?;
        let duration_s = seconds
            + anode_params()
                .map_err(anode_model)?
                .timing
                .calcine_handling_s;
        self.advance(b, duration_s)?;
        put(self, b, into, c.coke, r, rng)?;
        self.report_potmaterials(
            r,
            PotMaterialsEvaluation::Calcine {
                loss_fraction: c.loss_fraction,
                heat: c.heat,
                out_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn mix_anode_paste_op(
        &self,
        b: &mut Bench,
        filler: (&str, f64),
        pitch: (&str, f64),
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        check_cell_or_lot_empty(b, into)?;
        let taken = take_lot_portions(self, b, &[filler, pitch])?;
        let green =
            anode::mix(&taken[0], &taken[1], &self.chemistry.elements).map_err(anode_model)?;
        let duration_s = anode_params().map_err(anode_model)?.timing.mix_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        put(self, b, into, green, r, rng)?;
        self.report_potmaterials(r, PotMaterialsEvaluation::Mix { duration_s });
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bake_anode_op(
        &self,
        b: &mut Bench,
        lot: &str,
        temperature_k: f64,
        seconds: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        check_cell_or_lot_empty(b, into)?;
        let block = whole(self, b, lot)?;
        let e = &self.chemistry.elements;
        let baked = anode::bake(&block, temperature_k, seconds, e).map_err(anode_model)?;
        let out_mol = signed(&baked.volatiles, e, -1.0)?;
        let duration_s = seconds + anode_params().map_err(anode_model)?.timing.bake_handling_s;
        self.advance(b, duration_s)?;
        put(self, b, into, baked.anode, r, rng)?;
        self.report_potmaterials(
            r,
            PotMaterialsEvaluation::Bake {
                released: baked.released,
                heat: baked.heat,
                out_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_anode_carbon_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let e = &self.chemistry.elements;
        let truth = anode::assay(&taken[0], e).map_err(anode_model)?;
        let out_mol = signed(&taken[0], e, -1.0)?;
        let duration_s = anode_params().map_err(anode_model)?.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        for (value, instrument) in [
            (truth.ash, ASSAY_ASH),
            (truth.sulfur, ASSAY_SULFUR),
            (truth.volatile, ASSAY_VOLATILE),
        ] {
            reading(b, value, Unit::Fraction, lot, instrument, r, rng)?;
        }
        self.report_potmaterials(
            r,
            PotMaterialsEvaluation::AssayCarbon {
                truth,
                out_mol,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn make_hydrofluoric_acid_op(
        &self,
        b: &mut Bench,
        spar: (&str, f64),
        acid: (&str, f64),
        water: (&str, f64),
        temperature_k: f64,
        seconds: f64,
        acid_into: &str,
        residue_into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        two_empty(b, acid_into, residue_into)?;
        let taken = take_lot_portions(self, b, &[spar, acid, water])?;
        let e = &self.chemistry.elements;
        let g =
            fluoride::generate(&taken[0], &taken[1], temperature_k, seconds, e).map_err(model)?;
        let a = fluoride::absorb(&g.gas, &taken[2], e).map_err(model)?;
        let out_mol = signed(&a.vent, e, -1.0)?;
        let duration_s = seconds + fluoride_params().map_err(model)?.timing.generate_handling_s;
        self.advance(b, duration_s)?;
        hazard(r);
        put(self, b, acid_into, a.acid, r, rng)?;
        put(self, b, residue_into, g.residue, r, rng)?;
        self.report_potmaterials(
            r,
            PotMaterialsEvaluation::Acid {
                report: Box::new(g.report),
                strength: a.strength,
                out_mol,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn precipitate_cryolite_op(
        &self,
        b: &mut Bench,
        acid: (&str, f64),
        alumina: (&str, f64),
        soda: (&str, f64),
        cryolite_into: &str,
        liquor_into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        two_empty(b, cryolite_into, liquor_into)?;
        let taken = take_lot_portions(self, b, &[acid, alumina, soda])?;
        let e = &self.chemistry.elements;
        let c =
            fluoride::precipitate_cryolite(&taken[0], &taken[1], &taken[2], e).map_err(model)?;
        let mut water = Inv::default();
        water.add(
            Sp::Water,
            c.wash_water_kg / Sp::Water.kg_per_mol(e).map_err(model)?,
        );
        let mut exchange_mol = signed(&water.lot(WATER_MATERIAL, ""), e, 1.0)?;
        also(&mut exchange_mol, signed(&c.gas, e, -1.0)?);
        let duration_s = fluoride_params().map_err(model)?.timing.precipitate_s;
        self.advance(b, duration_s)?;
        hazard(r);
        put(self, b, cryolite_into, c.cryolite, r, rng)?;
        put(self, b, liquor_into, c.liquor, r, rng)?;
        self.report_potmaterials(
            r,
            PotMaterialsEvaluation::Cryolite {
                report: Box::new(c.report),
                exchange_mol,
                duration_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fluorinate_alumina_op(
        &self,
        b: &mut Bench,
        spar: (&str, f64),
        acid: (&str, f64),
        alumina: (&str, f64),
        temperature_k: f64,
        seconds: f64,
        solid_into: &str,
        residue_into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        two_empty(b, solid_into, residue_into)?;
        let taken = take_lot_portions(self, b, &[spar, acid, alumina])?;
        let e = &self.chemistry.elements;
        let p = fluoride_params().map_err(model)?;
        let g = fluoride::generate(
            &taken[0],
            &taken[1],
            p.works.generator_k,
            p.works.generator_s,
            e,
        )
        .map_err(model)?;
        let t =
            fluoride::fluorinate(&taken[2], &g.gas, temperature_k, seconds, e).map_err(model)?;
        let out_mol = signed(&t.gas, e, -1.0)?;
        let duration_s = seconds + p.works.generator_s + p.timing.tube_handling_s;
        self.advance(b, duration_s)?;
        hazard(r);
        put(self, b, solid_into, t.solid, r, rng)?;
        put(self, b, residue_into, g.residue, r, rng)?;
        self.report_potmaterials(
            r,
            PotMaterialsEvaluation::Fluorinate {
                report: Box::new(t.report),
                out_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_fluoride_solid_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let e = &self.chemistry.elements;
        let truth = fluoride::assay_solid(&taken[0], e).map_err(model)?;
        let out_mol = signed(&taken[0], e, -1.0)?;
        let duration_s = fluoride_params().map_err(model)?.timing.assay_s;
        self.advance(b, duration_s)?;
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        for (value, instrument) in [
            (truth.cryolite, ASSAY_CRYOLITE),
            (truth.aluminium_fluoride, ASSAY_ALUMINIUM_FLUORIDE),
            (truth.alumina, ASSAY_ALUMINA),
        ] {
            reading(b, value, Unit::Fraction, lot, instrument, r, rng)?;
        }
        self.report_potmaterials(
            r,
            PotMaterialsEvaluation::AssayFluoride {
                truth,
                out_mol,
                duration_s,
            },
        );
        Ok(())
    }

    pub(crate) fn assay_hydrofluoric_acid_op(
        &self,
        b: &mut Bench,
        lot: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.potmaterials()?;
        check_sample(sample_kg)?;
        let taken = take_lot_portions(self, b, &[(lot, sample_kg)])?;
        let e = &self.chemistry.elements;
        let truth = fluoride::assay_acid(&taken[0], e).map_err(model)?;
        let out_mol = signed(&taken[0], e, -1.0)?;
        let duration_s = fluoride_params().map_err(model)?.timing.assay_s;
        self.advance(b, duration_s)?;
        hazard(r);
        reading(b, sample_kg, Unit::Kilogram, lot, BALANCE, r, rng)?;
        reading(b, truth, Unit::Fraction, lot, ASSAY_HYDROFLUORIC, r, rng)?;
        self.report_potmaterials(
            r,
            PotMaterialsEvaluation::AssayAcid {
                truth,
                out_mol,
                duration_s,
            },
        );
        Ok(())
    }
}
