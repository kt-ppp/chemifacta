//! ADV1d the silicon bench (the electric furnace of Acheson 1893, the alkali assay of silicon, the chlorosilanes of Wöhler and
//! Buff 1857 and Berzelius 1824, and their rectification), on the electrochemistry bench's apparatus:
//! - run the electric furnace on quartz and carbon (`RunElectricFurnace`);
//! - dissolve a sample of the metal in lye and measure the hydrogen and the residue (`AssaySilicon`);
//! - chlorinate the metal with hydrogen chloride or chlorine (`ChlorinateSilicon`);
//! - rectify the chlorosilanes (`RectifyChlorosilane`) and analyse a cut (`AnalyseChlorosilane`).
//!
//! Chemistry stays in `chemifacta_core::silicon`; truths go into `Warning::Electro` (redacted by `player_view`); what the
//! player sees are `ElectroObservation`s with keys, no text. Every operation advances the clock. Carbon monoxide, hydrogen,
//! hydrogen chloride, chlorine and the vapour of the chlorosilanes go to the hood.

use std::{collections::BTreeMap, sync::OnceLock};

use chemifacta_core::{
    element::ElementTable,
    metallurgy::lot::Lot,
    silicon::{
        Inv, Sp,
        assay::{self, AssayReport},
        chlorination::{self, ChlorinationReport, Reagent},
        furnace::{self, FurnaceReport, FurnaceSettings, stock_inv},
        params::{SILICON_SOURCE, params},
        rectify::{self, ColumnSettings, RectifyReport, bubble_point_k},
        species::{
            ASSAY_SLURRY, CARBIDE_LUMP, CHARCOAL_STOCK, CHLORINATION_RESIDUE, CHLORINE_STOCK,
            CHLOROSILANE_CUT, COKE_STOCK, CRUDE_CHLOROSILANE, FURNACE_RESIDUE, HCL_STOCK,
            LYE_STOCK, POT_RESIDUE, QUARTZ_STOCK, SAND_STOCK, SILICA_FUME, SILICON_METAL,
        },
        thermo::Volatile,
        view::{SiliconLotView, view_lot},
    },
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        self, BALANCE, ElectroEvaluation, ElectroObservation, THERMOMETER, check_cell_or_lot_empty,
        core, reading, take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the ADV1d bench (replay selects it).
pub const MODEL_TAG: &str = "ADV1d-silicon-USGS-B2131-NBS-TN270-3";

pub const QUARTZ: &str = "si-quartz";
pub const SAND: &str = "si-sand";
pub const COKE: &str = "si-coke";
pub const CHARCOAL: &str = "si-charcoal";
pub const LYE: &str = "si-lye";
pub const HYDROGEN_CHLORIDE: &str = "si-hydrogen-chloride";
pub const CHLORINE: &str = "si-chlorine";
pub const ENERGY_METER: &str = "si-energy-meter";
pub const GAS_BURETTE: &str = "si-gas-burette";
pub const CHLORIDE_TITRATOR: &str = "si-chloride-titrator";
pub const HEAD_THERMOMETER: &str = "si-head-thermometer";

/// What is seen while working that is not a plain look. Keys only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiliconEvent {
    /// Carbon monoxide burns at the furnace mouth and a smoke of fine silica rises.
    FurnaceMouthFlame,
    /// A gas rises from the flask (hydrogen).
    GasFromFlask,
    /// Hydrogen chloride or chlorine went to the hood unreacted.
    AcidGasToHood,
    /// The liquid fumes in air (chlorosilane with the moisture of the air).
    FumingLiquid,
    /// The pot ran down to its minimum.
    PotRanLow,
    /// A stage of the column ran dry.
    ColumnRanDry,
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SiliconEvaluation {
    Furnace {
        report: FurnaceReport,
        duration_s: f64,
    },
    Assay {
        report: AssayReport,
        duration_s: f64,
    },
    Chlorinate {
        report: ChlorinationReport,
        vent: BTreeMap<String, f64>,
        duration_s: f64,
    },
    Rectify {
        report: RectifyReport,
        duration_s: f64,
    },
    Analyse {
        chloride_fraction: f64,
        boiling_point_k: Option<f64>,
        /// The sample, hydrolysed and washed down the drain, as elements.
        drained_mol: BTreeMap<String, f64>,
        duration_s: f64,
    },
}

fn formula_elements(out: &mut BTreeMap<String, f64>, formula: &str, mol: f64, sign: f64) {
    if let Ok(el) = ElementTable::builtin() {
        let mut m = BTreeMap::new();
        if chemifacta_core::silicon::species::add_elements(&mut m, formula, mol, &el).is_ok() {
            for (k, v) in m {
                *out.entry(k).or_insert(0.0) += sign * v;
            }
        }
    }
}

impl SiliconEvaluation {
    /// Elements leaving the bench (negative) or entering it (positive).
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Furnace { report, .. } => report.atmosphere_exchange(),
            Self::Assay { report, .. } => {
                BTreeMap::from([("H".to_owned(), -assay::hydrogen_atoms(report))])
            }
            Self::Chlorinate { vent, .. } => {
                let mut out = BTreeMap::new();
                for (f, n) in vent {
                    formula_elements(&mut out, f, *n, -1.0);
                }
                out
            }
            Self::Rectify { report, .. } => {
                let mut out = BTreeMap::new();
                for (v, n) in &report.vent_mol {
                    formula_elements(&mut out, v.species().spec().1, *n, -1.0);
                }
                out
            }
            Self::Analyse { drained_mol, .. } => {
                drained_mol.iter().map(|(k, v)| (k.clone(), -v)).collect()
            }
        }
    }
}

/// Time an ADV1d operation needs, s. `None` for other operations (or an invalid duration).
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let t = &params().ok()?.timing;
    let checked = |s: f64| (s.is_finite() && s >= 0.0).then_some(s);
    match op {
        Operation::RunElectricFurnace { duration_s, .. } => {
            checked(*duration_s).map(|d| t.furnace_overhead_s + d)
        }
        Operation::AssaySilicon { duration_s, .. } => {
            checked(*duration_s).map(|d| t.assay_overhead_s + d)
        }
        Operation::ChlorinateSilicon { duration_s, .. } => {
            checked(*duration_s).map(|d| t.chlorinate_overhead_s + d)
        }
        // The time of a rectification is a result of the column (the cuts and the pot decide when it stops).
        Operation::AnalyseChlorosilane { .. } => Some(t.analyse_s),
        _ => None,
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = SILICON_SOURCE.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("ADV1d-data-fnv1a64:{hash:016x}")
}

fn elements() -> Result<&'static ElementTable, LabError> {
    static E: OnceLock<Result<ElementTable, String>> = OnceLock::new();
    E.get_or_init(|| ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| LabError::Chemistry(e.clone()))
}

/// True for a lot this bench made or holds.
pub fn is_silicon_lot(lot: &Lot) -> bool {
    matches!(
        lot.material.as_str(),
        QUARTZ_STOCK
            | SAND_STOCK
            | COKE_STOCK
            | CHARCOAL_STOCK
            | SILICON_METAL
            | CARBIDE_LUMP
            | FURNACE_RESIDUE
            | SILICA_FUME
            | LYE_STOCK
            | ASSAY_SLURRY
            | HCL_STOCK
            | CHLORINE_STOCK
            | CRUDE_CHLOROSILANE
            | CHLORINATION_RESIDUE
            | CHLOROSILANE_CUT
            | POT_RESIDUE
    )
}

/// The materials the lots of this bench carry, for the research crate.
pub const MATERIALS: [&str; 16] = [
    QUARTZ_STOCK,
    SAND_STOCK,
    COKE_STOCK,
    CHARCOAL_STOCK,
    SILICON_METAL,
    CARBIDE_LUMP,
    FURNACE_RESIDUE,
    SILICA_FUME,
    LYE_STOCK,
    ASSAY_SLURRY,
    HCL_STOCK,
    CHLORINE_STOCK,
    CRUDE_CHLOROSILANE,
    CHLORINATION_RESIDUE,
    CHLOROSILANE_CUT,
    POT_RESIDUE,
];

pub fn view_silicon_lot(lot: &Lot) -> Result<Option<SiliconLotView>, LabError> {
    view_lot(lot).map_err(core)
}

fn event(r: &mut StepResult, vessel: &str, e: SiliconEvent) {
    r.observations.push(Observation {
        vessel: vessel.into(),
        kind: ObservationKind::Electro(ElectroObservation::SiliconEvent(e)),
    });
}

/// The bench: quartz, sand, coke, charcoal, lye, hydrogen chloride and chlorine, with the meters of the bench.
pub fn standard_bench() -> Result<Bench, LabError> {
    let e = elements()?;
    let p = params().map_err(core)?;
    let b = p.bench;
    let mut bench = electro::standard_bench()?;
    bench.lots.clear();
    let mut put = |id: &str, lot: Lot| {
        bench.lots.insert(id.into(), lot);
    };
    let oxides = |kg: f64, f: &[(Sp, f64)]| stock_inv(kg, f, e).map_err(core);
    put(
        QUARTZ,
        oxides(
            b.quartz_kg,
            &[
                (Sp::Quartz, b.quartz_sio2),
                (Sp::Al2O3, b.quartz_al2o3),
                (Sp::Fe2O3, b.quartz_fe2o3),
                (Sp::CaO, b.quartz_cao),
                (Sp::B2O3, b.quartz_b2o3),
                (Sp::P2O5, b.quartz_p2o5),
            ],
        )?
        .lot(QUARTZ_STOCK, ""),
    );
    put(
        SAND,
        oxides(
            b.sand_kg,
            &[
                (Sp::Quartz, b.sand_sio2),
                (Sp::Al2O3, b.sand_al2o3),
                (Sp::Fe2O3, b.sand_fe2o3),
                (Sp::CaO, b.sand_cao),
                (Sp::B2O3, b.sand_b2o3),
                (Sp::P2O5, b.sand_p2o5),
            ],
        )?
        .lot(SAND_STOCK, ""),
    );
    put(
        COKE,
        oxides(
            b.coke_kg,
            &[
                (Sp::Carbon, b.coke_carbon),
                (Sp::Quartz, b.coke_sio2),
                (Sp::Al2O3, b.coke_al2o3),
                (Sp::Fe2O3, b.coke_fe2o3),
                (Sp::CaO, b.coke_cao),
                (Sp::B2O3, b.coke_b2o3),
                (Sp::P2O5, b.coke_p2o5),
            ],
        )?
        .lot(COKE_STOCK, ""),
    );
    put(
        CHARCOAL,
        oxides(
            b.charcoal_kg,
            &[
                (Sp::Carbon, b.charcoal_carbon),
                (Sp::Quartz, b.charcoal_sio2),
                (Sp::Al2O3, b.charcoal_al2o3),
                (Sp::Fe2O3, b.charcoal_fe2o3),
                (Sp::CaO, b.charcoal_cao),
                (Sp::B2O3, b.charcoal_b2o3),
                (Sp::P2O5, b.charcoal_p2o5),
            ],
        )?
        .lot(CHARCOAL_STOCK, ""),
    );
    // Lye: sodium hydroxide at the stated molality in water, total mass `lye_kg`.
    let m = b.lye_naoh_mol_per_kg_water;
    let per_kg_water = m
        * (Sp::NaPlus.kg_per_mol(e).map_err(core)? + Sp::OhMinus.kg_per_mol(e).map_err(core)?)
        + 1.0;
    let water_kg = b.lye_kg / per_kg_water;
    let mut lye = Inv::default();
    lye.add(Sp::Water, water_kg / Sp::Water.kg_per_mol(e).map_err(core)?);
    lye.add(Sp::NaPlus, m * water_kg);
    lye.add(Sp::OhMinus, m * water_kg);
    put(LYE, lye.lot(LYE_STOCK, ""));
    let mut hcl = Inv::default();
    hcl.add(Sp::Hcl, b.hcl_kg / Sp::Hcl.kg_per_mol(e).map_err(core)?);
    put(HYDROGEN_CHLORIDE, hcl.lot(HCL_STOCK, ""));
    let mut cl = Inv::default();
    cl.add(
        Sp::Cl2,
        b.chlorine_kg / Sp::Cl2.kg_per_mol(e).map_err(core)?,
    );
    put(CHLORINE, cl.lot(CHLORINE_STOCK, ""));
    let instrument = |resolution, half| Instrument {
        kind: InstrumentKind::ProcessMeter,
        resolution,
        random_half_width: half,
        systematic_bias: 0.0,
        calibration: Calibration::Calibrated,
        uncalibrated_bias: 0.0,
    };
    let kwh_j = 3.6e6;
    bench.instruments.insert(
        ENERGY_METER.into(),
        instrument(
            b.furnace_kwh_resolution * kwh_j,
            b.furnace_kwh_half_width * kwh_j,
        ),
    );
    bench.instruments.insert(
        GAS_BURETTE.into(),
        instrument(b.gas_resolution, b.gas_half_width),
    );
    bench.instruments.insert(
        CHLORIDE_TITRATOR.into(),
        instrument(b.chloride_resolution, b.chloride_half_width),
    );
    bench.instruments.insert(
        HEAD_THERMOMETER.into(),
        instrument(b.head_resolution, b.head_half_width),
    );
    Ok(bench)
}

/// The ADV1d laboratory.
pub fn silicon_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_silicon(standard_bench()?, seed)
}

fn put_lot(
    b: &mut Bench,
    id: String,
    inv: &Inv,
    material: &str,
    elements: &ElementTable,
) -> Result<f64, LabError> {
    check_cell_or_lot_empty(b, &id)?;
    let lot = inv.lot(material, "");
    lot.validate(elements).map_err(core)?;
    let mass = lot.mass_kg(elements).map_err(core)?;
    b.lots.insert(id, lot);
    Ok(mass)
}

impl Lab {
    /// ADV1d: the electrochemistry bench with the silicon bench's stocks.
    pub fn new_silicon(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_electro(bench, seed)?;
        lab.silicon_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-14-silicon".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn silicon(&self) -> Result<(), LabError> {
        if self.silicon_mode {
            Ok(())
        } else {
            Err(LabError::Invalid(
                "use Lab::new_silicon for the silicon bench".into(),
            ))
        }
    }

    fn report_silicon(&self, r: &mut StepResult, e: SiliconEvaluation) {
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::Silicon(
                Box::new(e),
            ))));
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_electric_furnace_op(
        &self,
        b: &mut Bench,
        quartz: (&str, f64),
        carbon: (&str, f64),
        power_w: f64,
        duration_s: f64,
        operating_k: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.silicon()?;
        let outputs = [
            format!("{into}-metal"),
            format!("{into}-carbide"),
            format!("{into}-residue"),
            format!("{into}-fume"),
        ];
        for id in &outputs {
            check_cell_or_lot_empty(b, id)?;
        }
        let elements = &self.chemistry.elements;
        // Look first so that nothing is taken from a stock that does not fit.
        for (id, material) in [
            (quartz.0, [QUARTZ_STOCK, SAND_STOCK]),
            (carbon.0, [COKE_STOCK, CHARCOAL_STOCK]),
        ] {
            let lot = b
                .lots
                .get(id)
                .ok_or_else(|| LabError::MissingVessel(id.into()))?;
            if !material.contains(&lot.material.as_str()) {
                return Err(LabError::Invalid(
                    "the furnace takes quartz or sand with coke or charcoal".into(),
                ));
            }
        }
        let taken = take_lot_portions(self, b, &[quartz, carbon])?;
        let mut charge = Inv::from_lot(&taken[0]).map_err(core)?;
        charge.merge(&Inv::from_lot(&taken[1]).map_err(core)?);
        let run = furnace::run(
            &charge,
            FurnaceSettings {
                power_w,
                duration_s,
                operating_k,
            },
            elements,
        )
        .map_err(core)?;
        for (id, inv, material) in [
            (&outputs[0], &run.metal, SILICON_METAL),
            (&outputs[1], &run.carbide, CARBIDE_LUMP),
            (&outputs[2], &run.residue, FURNACE_RESIDUE),
            (&outputs[3], &run.fume, SILICA_FUME),
        ] {
            if !inv.is_empty() {
                put_lot(b, id.clone(), inv, material, elements)?;
            }
        }
        let p = params().map_err(core)?;
        let total_s = p.timing.furnace_overhead_s + duration_s;
        self.advance(b, total_s)?;
        r.warnings.push(Warning::IdealDispensing);
        for (_, kg) in [quartz, carbon] {
            reading(b, kg, Unit::Kilogram, into, BALANCE, r, rng)?;
        }
        reading(
            b,
            run.report.electricity_j,
            Unit::Joule,
            into,
            ENERGY_METER,
            r,
            rng,
        )?;
        if run.report.co_mol > 0.0 || run.report.sio_mol > 0.0 {
            event(r, into, SiliconEvent::FurnaceMouthFlame);
        }
        self.report_silicon(
            r,
            SiliconEvaluation::Furnace {
                report: run.report,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assay_silicon_op(
        &self,
        b: &mut Bench,
        sample: (&str, f64),
        lye: (&str, f64),
        duration_s: f64,
        temperature_k: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.silicon()?;
        check_cell_or_lot_empty(b, into)?;
        let sample_lot = b
            .lots
            .get(sample.0)
            .ok_or_else(|| LabError::MissingVessel(sample.0.into()))?;
        let lye_lot = b
            .lots
            .get(lye.0)
            .ok_or_else(|| LabError::MissingVessel(lye.0.into()))?;
        if !matches!(sample_lot.material.as_str(), SILICON_METAL | CARBIDE_LUMP)
            || lye_lot.material != LYE_STOCK
        {
            return Err(LabError::Invalid(
                "a sample of the metal goes into lye".into(),
            ));
        }
        let elements = &self.chemistry.elements;
        let taken = take_lot_portions(self, b, &[sample, lye])?;
        let sample_inv = Inv::from_lot(&taken[0]).map_err(core)?;
        let lye_inv = Inv::from_lot(&taken[1]).map_err(core)?;
        let run =
            assay::run(&sample_inv, &lye_inv, duration_s, temperature_k, elements).map_err(core)?;
        put_lot(b, into.into(), &run.slurry, ASSAY_SLURRY, elements)?;
        let total_s = params().map_err(core)?.timing.assay_overhead_s + duration_s;
        self.advance(b, total_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, sample.1, Unit::Kilogram, into, BALANCE, r, rng)?;
        reading(b, temperature_k, Unit::Kelvin, into, THERMOMETER, r, rng)?;
        reading(
            b,
            run.report.hydrogen_m3,
            Unit::CubicMetre,
            into,
            GAS_BURETTE,
            r,
            rng,
        )?;
        // The residue is filtered, dried and weighed.
        reading(
            b,
            run.report.residue_kg,
            Unit::Kilogram,
            into,
            BALANCE,
            r,
            rng,
        )?;
        event(r, into, SiliconEvent::GasFromFlask);
        self.report_silicon(
            r,
            SiliconEvaluation::Assay {
                report: run.report,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn chlorinate_silicon_op(
        &self,
        b: &mut Bench,
        sample: (&str, f64),
        reagent: (&str, f64),
        reactor_k: f64,
        duration_s: f64,
        trap_k: f64,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.silicon()?;
        let residue_id = format!("{into}-residue");
        check_cell_or_lot_empty(b, into)?;
        check_cell_or_lot_empty(b, &residue_id)?;
        let sample_lot = b
            .lots
            .get(sample.0)
            .ok_or_else(|| LabError::MissingVessel(sample.0.into()))?;
        let reagent_lot = b
            .lots
            .get(reagent.0)
            .ok_or_else(|| LabError::MissingVessel(reagent.0.into()))?;
        if !matches!(sample_lot.material.as_str(), SILICON_METAL | CARBIDE_LUMP) {
            return Err(LabError::Invalid(
                "the reactor takes a sample of the metal".into(),
            ));
        }
        let which = match reagent_lot.material.as_str() {
            HCL_STOCK => Reagent::Hcl,
            CHLORINE_STOCK => Reagent::Cl2,
            _ => {
                return Err(LabError::Invalid(
                    "the reactor takes hydrogen chloride or chlorine".into(),
                ));
            }
        };
        let elements = &self.chemistry.elements;
        let taken = take_lot_portions(self, b, &[sample, reagent])?;
        let sample_inv = Inv::from_lot(&taken[0]).map_err(core)?;
        let gas_inv = Inv::from_lot(&taken[1]).map_err(core)?;
        let reagent_mol = match which {
            Reagent::Hcl => gas_inv.get(Sp::Hcl),
            Reagent::Cl2 => gas_inv.get(Sp::Cl2),
        };
        let run = chlorination::run(
            &sample_inv,
            which,
            reagent_mol,
            reactor_k,
            duration_s,
            trap_k,
            elements,
        )
        .map_err(core)?;
        let mut condensate_mass = 0.0;
        if !run.condensate.is_empty() {
            condensate_mass = put_lot(
                b,
                into.into(),
                &run.condensate,
                CRUDE_CHLOROSILANE,
                elements,
            )?;
        }
        if !run.residue.is_empty() {
            put_lot(b, residue_id, &run.residue, CHLORINATION_RESIDUE, elements)?;
        }
        let total_s = params().map_err(core)?.timing.chlorinate_overhead_s + duration_s;
        self.advance(b, total_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, sample.1, Unit::Kilogram, into, BALANCE, r, rng)?;
        reading(b, reactor_k, Unit::Kelvin, into, THERMOMETER, r, rng)?;
        if condensate_mass > 0.0 {
            reading(b, condensate_mass, Unit::Kilogram, into, BALANCE, r, rng)?;
            event(r, into, SiliconEvent::FumingLiquid);
        }
        if run
            .vent
            .iter()
            .any(|(f, n)| (f == "HCl" || f == "Cl2") && *n > 0.0)
        {
            event(r, into, SiliconEvent::AcidGasToHood);
        }
        self.report_silicon(
            r,
            SiliconEvaluation::Chlorinate {
                report: run.report,
                vent: run.vent,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rectify_chlorosilane_op(
        &self,
        b: &mut Bench,
        feed: &str,
        settings: &ColumnSettings,
        into: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.silicon()?;
        let pot_id = format!("{into}-pot");
        let cut_ids: Vec<String> = (1..=settings.head_limits_k.len())
            .map(|i| format!("{into}-cut{i}"))
            .collect();
        for id in cut_ids.iter().chain(std::iter::once(&pot_id)) {
            check_cell_or_lot_empty(b, id)?;
        }
        let lot = b
            .lots
            .get(feed)
            .ok_or_else(|| LabError::MissingVessel(feed.into()))?;
        if !matches!(lot.material.as_str(), CRUDE_CHLOROSILANE | CHLOROSILANE_CUT) {
            return Err(LabError::Invalid(
                "the column takes chlorosilane liquid".into(),
            ));
        }
        let elements = &self.chemistry.elements;
        let feed_inv = Inv::from_lot(lot).map_err(core)?;
        let run = rectify::run(&feed_inv, settings, elements).map_err(core)?;
        b.lots.remove(feed);
        let mut masses = Vec::new();
        for (id, inv) in cut_ids.iter().zip(&run.receivers) {
            if !inv.is_empty() {
                masses.push(put_lot(b, id.clone(), inv, CHLOROSILANE_CUT, elements)?);
            }
        }
        if !run.pot.is_empty() {
            masses.push(put_lot(b, pot_id, &run.pot, POT_RESIDUE, elements)?);
        }
        let total_s = params().map_err(core)?.timing.rectify_overhead_s + run.report.run_s;
        self.advance(b, total_s)?;
        r.warnings.push(Warning::IdealDispensing);
        for m in masses {
            reading(b, m, Unit::Kilogram, into, BALANCE, r, rng)?;
        }
        reading(
            b,
            run.report.head_k,
            Unit::Kelvin,
            into,
            HEAD_THERMOMETER,
            r,
            rng,
        )?;
        event(r, into, SiliconEvent::FumingLiquid);
        match run.report.stop {
            rectify::Stop::PotLow => event(r, into, SiliconEvent::PotRanLow),
            rectify::Stop::ColumnDry => event(r, into, SiliconEvent::ColumnRanDry),
            _ => {}
        }
        self.report_silicon(
            r,
            SiliconEvaluation::Rectify {
                report: run.report,
                duration_s: total_s,
            },
        );
        Ok(())
    }

    pub(crate) fn analyse_chlorosilane_op(
        &self,
        b: &mut Bench,
        lot_id: &str,
        sample_kg: f64,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        self.silicon()?;
        let lot = b
            .lots
            .get(lot_id)
            .ok_or_else(|| LabError::MissingVessel(lot_id.into()))?;
        if !matches!(
            lot.material.as_str(),
            CRUDE_CHLOROSILANE | CHLOROSILANE_CUT | POT_RESIDUE
        ) {
            return Err(LabError::Invalid(
                "this analysis takes chlorosilane liquid".into(),
            ));
        }
        let elements = &self.chemistry.elements;
        let taken = take_lot_portions(self, b, &[(lot_id, sample_kg)])?;
        let inv = Inv::from_lot(&taken[0]).map_err(core)?;
        let mass = inv.mass_kg(elements).map_err(core)?;
        // The chloride of the hydrolysed sample, titrated with silver nitrate: the mass fraction of chlorine.
        let drained_mol = inv.element_mol(elements).map_err(core)?;
        let cl_atoms = drained_mol.get("Cl").copied().unwrap_or(0.0);
        let cl_kg_per_mol = Sp::Cl2.kg_per_mol(elements).map_err(core)? / 2.0;
        let chloride_fraction = cl_atoms * cl_kg_per_mol / mass;
        // The boiling point of the liquid part at atmospheric pressure.
        let mut x = [0.0; 4];
        for (i, v) in Volatile::ALL.iter().enumerate() {
            x[i] = inv.get(v.species());
        }
        let total: f64 = x.iter().sum();
        let boiling_point_k = if total > 0.0 {
            for xi in &mut x {
                *xi /= total;
            }
            bubble_point_k(&x, assay::ATMOSPHERIC_PA, 320.0).ok()
        } else {
            None
        };
        let duration_s = params().map_err(core)?.timing.analyse_s;
        self.advance(b, duration_s)?;
        r.warnings.push(Warning::IdealDispensing);
        reading(b, sample_kg, Unit::Kilogram, lot_id, BALANCE, r, rng)?;
        reading(
            b,
            chloride_fraction,
            Unit::Fraction,
            lot_id,
            CHLORIDE_TITRATOR,
            r,
            rng,
        )?;
        if let Some(t) = boiling_point_k {
            reading(b, t, Unit::Kelvin, lot_id, HEAD_THERMOMETER, r, rng)?;
        }
        event(r, lot_id, SiliconEvent::FumingLiquid);
        self.report_silicon(
            r,
            SiliconEvaluation::Analyse {
                chloride_fraction,
                boiling_point_k,
                drained_mol,
                duration_s,
            },
        );
        Ok(())
    }
}
