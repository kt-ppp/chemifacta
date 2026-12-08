//! The draft steps of the benches: grams, mL, ℃, hours and minutes as the
//! screen writes them, turned into laboratory operations.

use super::*;
use chemifacta_core::electro::lead_acid::Direction;
use chemifacta_lab::{
    cuprous as copper_bench, lead_acid as lead_bench, photo as photo_bench,
    provisions::{self as pv, ProvisionStep as S},
    silicon as silicon_bench,
};

/// One step of a draft. `auto:<tag>` names the newest container of that tag
/// (also one the same work makes), `auto:cell` the newest cell.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Step {
    Observe {
        target: String,
    },
    Disassemble {
        cell: String,
    },
    LaAcid {
        specific_gravity: f64,
        grams: f64,
    },
    LaPaste {
        grid: String,
        grid_grams: f64,
        litharge: String,
        litharge_grams: f64,
    },
    LaAssemble {
        negative: String,
        negative_grams: f64,
        positive: String,
        positive_grams: f64,
        acid: String,
        acid_grams: f64,
        gap_mm: f64,
    },
    LaRun {
        charge: bool,
        current_a: f64,
        hours: f64,
        temperature_c: f64,
        /// 0: no limit.
        cutoff_v: f64,
    },
    LaHydrometer {
        target: String,
    },
    LaTitrate {
        lot: String,
        grams: f64,
    },
    DcLiquid {
        parts: Vec<(String, f64)>,
    },
    DcAssemble {
        zinc: String,
        zinc_grams: f64,
        ore: String,
        ore_grams: f64,
        carbon: String,
        carbon_grams: f64,
        liquid: String,
        liquid_grams: f64,
    },
    DcRun {
        load_ohm: f64,
        hours: f64,
        temperature_c: f64,
        cutoff_v: f64,
    },
    DcRest {
        hours: f64,
        temperature_c: f64,
    },
    DcAssay {
        lot: String,
        grams: f64,
    },
    NiRoast {
        lot: String,
        grams: f64,
        temperature_c: f64,
        air_percent: f64,
        minutes: f64,
    },
    NiSmelt {
        calcine: String,
        grams: f64,
        fluxes: Vec<(String, f64)>,
        minutes: f64,
    },
    NiRefine {
        matte: String,
        grams: f64,
        fluxes: Vec<(String, f64)>,
    },
    NiDeadRoast {
        lot: String,
        grams: f64,
        temperature_c: f64,
        air_percent: f64,
        minutes: f64,
    },
    NiReduce {
        oxide: String,
        grams: f64,
        charcoal: String,
        charcoal_grams: f64,
        temperature_c: f64,
        minutes: f64,
    },
    NiHydroxide {
        oxide: String,
        grams: f64,
        acid: String,
        acid_grams: f64,
        soda: String,
        soda_grams: f64,
    },
    NiAssemble {
        hydroxide: String,
        hydroxide_grams: f64,
        conductor: String,
        conductor_grams: f64,
        iron: String,
        iron_grams: f64,
        liquid: String,
        liquid_grams: f64,
    },
    NiRun {
        charge: bool,
        current_a: f64,
        hours: f64,
        temperature_c: f64,
        limit_v: f64,
    },
    NiAssay {
        lot: String,
        grams: f64,
    },
    PhMix {
        parts: Vec<(String, f64)>,
    },
    PhDissolve {
        silver_grams: f64,
        acid_grams: f64,
    },
    PhCoat {
        substrate: String,
        salt: String,
        salt_grams: f64,
        silver: String,
        silver_grams: f64,
    },
    PhExpose {
        sheet: String,
        light: String,
        distance_m: f64,
        seconds: f64,
        wedge: bool,
    },
    PhImmerse {
        sheet: String,
        bath: String,
        minutes: f64,
        temperature_c: f64,
    },
    PhDensity {
        sheet: String,
        /// The step of the wedge, counted from 1.
        step: u32,
    },
    PhWeigh {
        sheet: String,
    },
    PhMirror {
        liquid: String,
        reducer: String,
        minutes: f64,
        temperature_c: f64,
    },
    PhReadMirror {
        plate: String,
    },
    PhRecover {
        bath: String,
        iron_grams: f64,
        minutes: f64,
        temperature_c: f64,
    },
    DpStrip {
        bittern: String,
        bittern_grams: f64,
        chlorine: String,
        chlorine_grams: f64,
        water: String,
        water_grams: f64,
        iron: String,
        iron_grams: f64,
    },
    DpSalt {
        liquor: String,
        potash: String,
    },
    DpAssay {
        lot: String,
        grams: f64,
    },
    DpEmulsify {
        gelatin: String,
        gelatin_grams: f64,
        bromide: String,
        bromide_grams: f64,
        silver: String,
        silver_grams: f64,
        water: String,
        water_grams: f64,
        temperature_c: f64,
    },
    DpRipen {
        emulsion: String,
        temperature_c: f64,
        hours: f64,
    },
    DpWash {
        emulsion: String,
        water: String,
        water_grams: f64,
        minutes: f64,
    },
    DpCoat {
        emulsion: String,
        grams: f64,
    },
    SiFurnace {
        quartz: String,
        quartz_grams: f64,
        carbon: String,
        carbon_grams: f64,
        power_kw: f64,
        hours: f64,
        temperature_c: f64,
    },
    SiAssay {
        sample: String,
        grams: f64,
        lye_grams: f64,
        minutes: f64,
        temperature_c: f64,
    },
    SiChlorinate {
        sample: String,
        grams: f64,
        chlorine: bool,
        reagent_grams: f64,
        temperature_c: f64,
        minutes: f64,
        trap_c: f64,
    },
    SiRectify {
        feed: String,
        stages: u32,
        reflux: f64,
        power_kw: f64,
        condenser_c: f64,
        head_limits_c: Vec<f64>,
        hours: f64,
    },
    SiAnalyse {
        lot: String,
        grams: f64,
    },
    CxWeigh {
        lot: String,
    },
    CxOxidize {
        plate: String,
        temperature_c: f64,
        minutes: f64,
        quench: bool,
    },
    CxPolish {
        plate: String,
    },
    CxReduce {
        vitriol_ml: f64,
        /// 0: left out (so is the sugar).
        rochelle_ml: f64,
        lye_ml: f64,
        sugar_ml: f64,
        temperature_c: f64,
        minutes: f64,
    },
    CxFilter {
        slurry: String,
    },
    CxTest {
        sample: String,
        reagent: String,
        /// 0: not diluted.
        water_ml: f64,
    },
    CxHydrogen {
        sample: String,
        grams: f64,
        temperature_c: f64,
    },
    PvWash {
        stock: String,
        water_grams: f64,
    },
    PvLime {
        stock: String,
        lime: String,
        lime_grams: f64,
        water_grams: f64,
        temperature_c: f64,
        days: f64,
    },
    PvDelime {
        stock: String,
        acid: String,
        acid_grams: f64,
        water_grams: f64,
    },
    PvDemineralise {
        bone: String,
        acid: String,
        acid_grams: f64,
        water_grams: f64,
        temperature_c: f64,
        days: f64,
    },
    PvPhosphate {
        leach: String,
        lime: String,
        lime_grams: f64,
    },
    PvBoil {
        stock: String,
        water_grams: f64,
        temperature_c: f64,
        hours: f64,
    },
    PvBlend {
        first: String,
        second: String,
    },
    PvClarify {
        liquor: String,
        acid: String,
        acid_grams: f64,
    },
    PvEvaporate {
        liquor: String,
        solids_percent: f64,
        temperature_c: f64,
    },
    PvDryGelatin {
        jelly: String,
        temperature_c: f64,
    },
    PvPack {
        sheets: String,
    },
    PvRasp {
        tuber: String,
        tuber_grams: f64,
        water_grams: f64,
        fineness: f64,
    },
    PvSettle {
        milk: String,
        water_grams: f64,
        hours: f64,
        washings: u8,
    },
    PvDryStarch {
        cake: String,
        temperature_c: f64,
    },
    PvCure {
        food: String,
        food_grams: f64,
        salt: String,
        salt_grams: f64,
        liquid: String,
        liquid_grams: f64,
        thickness_mm: f64,
        temperature_c: f64,
        days: f64,
    },
    PvExamine {
        lot: String,
        test: chemifacta_core::provisions::view::Test,
    },
}

/// The screen measures the cuprous oxide bench's liquids in mL and the bench
/// takes them by mass: 1 mL as 1 g [simplification: the solutions are about
/// 1.0 to 1.15 g/mL and the data has no densities].
const KG_PER_ML: f64 = 1e-3;
/// The fixed procedure of the cuprous oxide bench (not a player's setting):
/// the water a filtered precipitate is washed with, and the pinch and the
/// reagent of one test tube.
const WASH_KG: f64 = 0.2;
const TEST_SAMPLE_KG: f64 = 2.0e-4;
const TEST_REAGENT_KG: f64 = 0.02;

fn liquid_kg(ml: f64) -> Result<f64, Fail> {
    if ml.is_finite() && ml >= 0.0 {
        Ok(ml * KG_PER_ML)
    } else {
        Err(Fail::Code("invalid_setting"))
    }
}

/// The column stands this long under total reflux before the first cut
/// (a fixed procedure of the bench, not a player's setting).
const EQUILIBRATE_S: f64 = 1800.0;

fn kg(grams: f64) -> Result<f64, Fail> {
    if grams.is_finite() && grams > 0.0 {
        Ok(grams * 1e-3)
    } else {
        Err(Fail::Code("invalid_setting"))
    }
}

/// A mass that may be nothing (a salt or a liquid left out), kg.
fn amount(grams: f64) -> Result<f64, Fail> {
    if grams.is_finite() && grams >= 0.0 {
        Ok(grams * 1e-3)
    } else {
        Err(Fail::Code("invalid_setting"))
    }
}

fn provision(step: S) -> Operation {
    Operation::Provision(step)
}

fn kelvin(celsius: f64) -> f64 {
    celsius + 273.15
}

fn above_zero(x: f64) -> Option<f64> {
    (x > 0.0).then_some(x)
}

/// The newest non-empty container or cell of `auto:<tag>`; any other name as is.
pub(super) fn lot_id(kind: Kind, lab: &Lab, name: &str) -> Result<String, Fail> {
    let Some(tag) = name.strip_prefix("auto:") else {
        return Ok(name.to_owned());
    };
    lab.state()
        .lots
        .iter()
        .filter(|(id, lot)| {
            let (t, number) = tag_of(kind, id);
            number > 0 && t == tag && lot.mass_kg(elements()).is_ok_and(|kg| kg > 0.0)
        })
        .max_by_key(|(id, _)| tag_of(kind, id).1)
        .map(|(id, _)| id.clone())
        .ok_or(Fail::Code("short"))
}

/// `auto:cell` (a bench has one kind of cell), `auto:paper`, `auto:glass`,
/// `auto:emulsion`, `auto:dry-plate`.
fn cell_id(kind: Kind, lab: &Lab, name: &str) -> Result<String, Fail> {
    let Some(want) = name.strip_prefix("auto:") else {
        return Ok(name.to_owned());
    };
    cells_view(kind, lab)
        .iter()
        .rev()
        .find(|c| want == "cell" || c["kind"] == want)
        .and_then(|c| c["id"].as_str().map(str::to_owned))
        .ok_or(Fail::Code("no_cell"))
}

fn parts_kg(kind: Kind, lab: &Lab, parts: &[(String, f64)]) -> Result<Vec<(String, f64)>, Fail> {
    parts
        .iter()
        .map(|(name, grams)| Ok((lot_id(kind, lab, name)?, kg(*grams)?)))
        .collect()
}

/// The stocks of the bench that make up an acid of `specific_gravity`.
fn acid_parts(specific_gravity: f64, total_kg: f64) -> Result<Vec<(String, f64)>, Fail> {
    let strongest = lead_acid::params::params()
        .map_err(reason)?
        .bench
        .oil_of_vitriol_h2so4_mass_fraction;
    let reading = |w: f64| hydrometer_reading(w, 293.15).map_err(reason);
    // Bisection on the hydrometer table (to 50 % acid, about 1.39).
    let (mut low, mut high) = (0.0, 0.5);
    if !(specific_gravity > reading(low)? && specific_gravity < reading(high)?) {
        return Err(Fail::Code("invalid_setting"));
    }
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if reading(middle)? < specific_gravity {
            low = middle;
        } else {
            high = middle;
        }
    }
    let vitriol = total_kg * low / strongest;
    Ok(vec![
        (lead_bench::WATER.to_owned(), total_kg - vitriol),
        (lead_bench::OIL_OF_VITRIOL_STOCK.to_owned(), vitriol),
    ])
}

/// Whether thiosulphate went into this liquid (a fixing bath).
fn fixes(kind: Kind, file: &AdvFile, parts: &[(String, f64)]) -> bool {
    let mut stocks = Vec::new();
    for (id, _) in parts {
        stocks_in(kind, &steps_of(file), id, 0, &mut stocks);
    }
    stocks.iter().any(|s| s == photo_bench::THIOSULFATE)
}

pub(super) fn run_step(
    kind: Kind,
    file: &mut AdvFile,
    live_lab: &mut Option<Lab>,
    step: &Step,
) -> Result<(), Fail> {
    // Several operations make one step: the newest containers are looked up
    // before each.
    if let Step::NiHydroxide {
        oxide,
        grams,
        acid,
        acid_grams,
        soda,
        soda_grams,
    } = step
    {
        let lab = ensure_lab(kind, file, live_lab)?;
        let oxide = lot_id(kind, lab, oxide)?;
        let acid = lot_id(kind, lab, acid)?;
        let soda = lot_id(kind, lab, soda)?;
        let liquor = new_id(kind, file, "liquor");
        let residue = new_id(kind, file, "residue");
        execute_on(
            kind,
            file,
            live_lab,
            Operation::DissolveNickelOxide {
                oxide: (oxide, kg(*grams)?),
                acid: (acid, kg(*acid_grams)?),
                into: liquor.clone(),
                residue_out: residue,
            },
        )?;
        let lab = ensure_lab(kind, file, live_lab)?;
        let liquor_kg = lab
            .state()
            .lots
            .get(&liquor)
            .and_then(|lot| lot.mass_kg(elements()).ok())
            .ok_or(Fail::Code("short"))?;
        let into = new_id(kind, file, "cake");
        let filtrate = new_id(kind, file, "filtrate");
        return execute_on(
            kind,
            file,
            live_lab,
            Operation::PrecipitateNickelHydroxide {
                liquor: (liquor, liquor_kg),
                soda: (soda, kg(*soda_grams)?),
                into,
                filtrate_out: filtrate,
            },
        );
    }
    let lab = ensure_lab(kind, file, live_lab)?;
    let op = operation(kind, file, lab, step)?;
    execute_on(kind, file, live_lab, op)
}

fn operation(kind: Kind, file: &AdvFile, lab: &Lab, step: &Step) -> Result<Operation, Fail> {
    let lot = |name: &str| lot_id(kind, lab, name);
    let cell = |name: &str| cell_id(kind, lab, name);
    let new = |tag: &str| new_id(kind, file, tag);
    Ok(match step {
        Step::Observe { target } => {
            let target = if lab.state().lots.contains_key(target) {
                target.clone()
            } else if matches!(
                target.as_str(),
                "auto:cell" | "auto:paper" | "auto:glass" | "auto:emulsion" | "auto:dry-plate"
            ) || lab.state().electro_cells.contains_key(target)
            {
                cell(target)?
            } else {
                lot(target)?
            };
            Operation::ObserveElectro { target }
        }
        Step::Disassemble { cell: name } => {
            let id = cell(name)?;
            let [anode, cathode, liquid] = match kind {
                Kind::LeadAcid => ["positive", "negative", "acid"],
                Kind::DryCell => ["can", "usedmix", "paste"],
                _ => ["positive", "negative", "potash"],
            };
            Operation::DisassembleElectroCell {
                cell: id,
                anode_out: new(anode),
                cathode_out: new(cathode),
                anolyte_out: new(liquid),
                catholyte_out: None,
            }
        }
        Step::LaAcid {
            specific_gravity,
            grams,
        } => Operation::PrepareAccumulatorAcid {
            parts: acid_parts(*specific_gravity, kg(*grams)?)?,
            into: new("acid"),
        },
        Step::LaPaste {
            grid,
            grid_grams,
            litharge,
            litharge_grams,
        } => Operation::PastePlate {
            grid: lot(grid)?,
            grid_kg: kg(*grid_grams)?,
            litharge: lot(litharge)?,
            litharge_kg: kg(*litharge_grams)?,
            into: new("plate"),
        },
        Step::LaAssemble {
            negative,
            negative_grams,
            positive,
            positive_grams,
            acid,
            acid_grams,
            gap_mm,
        } => {
            // 「塗った板」 twice: the newest is the positive, the one before
            // it the negative.
            let positive = lot(positive)?;
            let negative = if negative == "auto:plate" && positive.contains("-m-plate-") {
                let number = tag_of(kind, &positive).1;
                lab.state()
                    .lots
                    .keys()
                    .filter(|id| {
                        let (tag, n) = tag_of(kind, id);
                        tag == "plate" && n < number
                    })
                    .max_by_key(|id| tag_of(kind, id).1)
                    .cloned()
                    .ok_or(Fail::Code("short"))?
            } else {
                lot(negative)?
            };
            Operation::AssembleAccumulator {
                cell: new("cell"),
                negative,
                negative_kg: kg(*negative_grams)?,
                positive,
                positive_kg: kg(*positive_grams)?,
                acid: lot(acid)?,
                acid_kg: kg(*acid_grams)?,
                gap_m: gap_mm * 1e-3,
            }
        }
        Step::LaRun {
            charge,
            current_a,
            hours,
            temperature_c,
            cutoff_v,
        } => Operation::RunAccumulator {
            cell: cell("auto:cell")?,
            direction: if *charge {
                Direction::Charge
            } else {
                Direction::Discharge
            },
            current_a: *current_a,
            duration_s: hours * 3600.0,
            temperature_k: kelvin(*temperature_c),
            cutoff_v: above_zero(*cutoff_v),
        },
        Step::LaHydrometer { target } => Operation::ReadAccumulatorHydrometer {
            target: if target == "auto:cell" {
                cell(target)?
            } else {
                lot(target)?
            },
        },
        Step::LaTitrate { lot: name, grams } => Operation::AssayAccumulatorAcid {
            lot: lot(name)?,
            sample_kg: kg(*grams)?,
        },
        Step::DcLiquid { parts } => Operation::PrepareDryCellElectrolyte {
            parts: parts_kg(kind, lab, parts)?,
            into: new("liquid"),
        },
        Step::DcAssemble {
            zinc,
            zinc_grams,
            ore,
            ore_grams,
            carbon,
            carbon_grams,
            liquid,
            liquid_grams,
        } => Operation::AssembleDryCell {
            id: new("cell"),
            zinc: (lot(zinc)?, kg(*zinc_grams)?),
            ore: (lot(ore)?, kg(*ore_grams)?),
            carbon: (lot(carbon)?, kg(*carbon_grams)?),
            electrolyte: (lot(liquid)?, kg(*liquid_grams)?),
        },
        Step::DcRun {
            load_ohm,
            hours,
            temperature_c,
            cutoff_v,
        } => Operation::RunDryCell {
            cell: cell("auto:cell")?,
            load_ohm: Some(*load_ohm),
            duration_s: hours * 3600.0,
            temperature_k: kelvin(*temperature_c),
            cutoff_v: above_zero(*cutoff_v),
        },
        Step::DcRest {
            hours,
            temperature_c,
        } => Operation::RunDryCell {
            cell: cell("auto:cell")?,
            load_ohm: None,
            duration_s: hours * 3600.0,
            temperature_k: kelvin(*temperature_c),
            cutoff_v: None,
        },
        Step::DcAssay { lot: name, grams } => Operation::AssayManganeseOre {
            lot: lot(name)?,
            sample_kg: kg(*grams)?,
        },
        Step::NiRoast {
            lot: name,
            grams,
            temperature_c,
            air_percent,
            minutes,
        } => Operation::RoastNickelOre {
            lot: lot(name)?,
            mass_kg: kg(*grams)?,
            temperature_k: kelvin(*temperature_c),
            air_ratio: air_percent / 100.0,
            hold_s: minutes * 60.0,
            into: new("calcine"),
        },
        Step::NiSmelt {
            calcine,
            grams,
            fluxes,
            minutes,
        } => Operation::SmeltNickelMatte {
            calcine: (lot(calcine)?, kg(*grams)?),
            fluxes: parts_kg(kind, lab, fluxes)?,
            hold_s: minutes * 60.0,
            matte_out: new("matte"),
            slag_out: new("slag"),
        },
        Step::NiRefine {
            matte,
            grams,
            fluxes,
        } => Operation::RefineNickelMatte {
            matte: (lot(matte)?, kg(*grams)?),
            fluxes: parts_kg(kind, lab, fluxes)?,
            into: new("refined"),
            slag_out: new("rslag"),
        },
        Step::NiDeadRoast {
            lot: name,
            grams,
            temperature_c,
            air_percent,
            minutes,
        } => Operation::DeadRoastNickelMatte {
            lot: lot(name)?,
            mass_kg: kg(*grams)?,
            temperature_k: kelvin(*temperature_c),
            air_ratio: air_percent / 100.0,
            hold_s: minutes * 60.0,
            into: new("oxide"),
        },
        Step::NiReduce {
            oxide,
            grams,
            charcoal,
            charcoal_grams,
            temperature_c,
            minutes,
        } => Operation::ReduceNickelOxide {
            oxide: (lot(oxide)?, kg(*grams)?),
            charcoal: (lot(charcoal)?, kg(*charcoal_grams)?),
            temperature_k: kelvin(*temperature_c),
            hold_s: minutes * 60.0,
            into: new("metal"),
        },
        Step::NiHydroxide { .. } => return Err(Fail::Code("invalid_setting")),
        Step::NiAssemble {
            hydroxide,
            hydroxide_grams,
            conductor,
            conductor_grams,
            iron,
            iron_grams,
            liquid,
            liquid_grams,
        } => Operation::AssembleNickelIronCell {
            id: new("cell"),
            hydroxide: (lot(hydroxide)?, kg(*hydroxide_grams)?),
            conductor: (lot(conductor)?, kg(*conductor_grams)?),
            iron: (lot(iron)?, kg(*iron_grams)?),
            electrolyte: (lot(liquid)?, kg(*liquid_grams)?),
        },
        Step::NiRun {
            charge,
            current_a,
            hours,
            temperature_c,
            limit_v,
        } => Operation::RunNickelIronCell {
            cell: cell("auto:cell")?,
            direction: if *charge {
                NickelIronDirection::Charge
            } else {
                NickelIronDirection::Discharge
            },
            current_a: *current_a,
            duration_s: hours * 3600.0,
            temperature_k: kelvin(*temperature_c),
            limit_v: above_zero(*limit_v),
        },
        Step::NiAssay { lot: name, grams } => Operation::AssayNickelSample {
            lot: lot(name)?,
            sample_kg: kg(*grams)?,
        },
        Step::PhMix { parts } => {
            let parts = parts_kg(kind, lab, parts)?;
            let tag = if fixes(kind, file, &parts) {
                "fix"
            } else {
                "mix"
            };
            Operation::MixPhotoSolutions {
                into: new(tag),
                parts,
            }
        }
        Step::PhDissolve {
            silver_grams,
            acid_grams,
        } => Operation::DissolveSilverInAcid {
            silver: photo_bench::SILVER.to_owned(),
            silver_kg: kg(*silver_grams)?,
            acid: photo_bench::NITRIC_ACID.to_owned(),
            acid_kg: kg(*acid_grams)?,
            into: new("nitrate"),
        },
        Step::PhCoat {
            substrate,
            salt,
            salt_grams,
            silver,
            silver_grams,
        } => Operation::CoatPhotoSheet {
            sheet: new("sheet"),
            substrate: match substrate.as_str() {
                "paper" => Substrate::Paper,
                "glass" => Substrate::Glass,
                _ => return Err(Fail::Code("invalid_setting")),
            },
            salt: lot(salt)?,
            salt_kg: kg(*salt_grams)?,
            silver: lot(silver)?,
            silver_kg: kg(*silver_grams)?,
        },
        Step::PhExpose {
            sheet,
            light,
            distance_m,
            seconds,
            wedge,
        } => Operation::ExposePhotoSheet {
            sheet: cell(sheet)?,
            light: match light.as_str() {
                "sun" => LightSource::Sun,
                "overcast" => LightSource::Overcast,
                "shade" => LightSource::Shade,
                "candle" => LightSource::Candle {
                    distance_m: *distance_m,
                },
                _ => return Err(Fail::Code("invalid_setting")),
            },
            duration_s: *seconds,
            wedge: *wedge,
        },
        Step::PhImmerse {
            sheet,
            bath,
            minutes,
            temperature_c,
        } => Operation::ImmersePhotoSheet {
            sheet: cell(sheet)?,
            bath: lot(bath)?,
            duration_s: minutes * 60.0,
            temperature_k: kelvin(*temperature_c),
        },
        Step::PhDensity { sheet, step } => Operation::ReadPhotoDensity {
            sheet: cell(sheet)?,
            zone: usize::try_from(*step)
                .ok()
                .and_then(|s| s.checked_sub(1))
                .ok_or(Fail::Code("invalid_setting"))?,
        },
        Step::PhWeigh { sheet } => Operation::WeighPhotoSheet {
            sheet: cell(sheet)?,
        },
        Step::PhMirror {
            liquid,
            reducer,
            minutes,
            temperature_c,
        } => Operation::MakeSilverMirror {
            plate: new("plate"),
            liquid: lot(liquid)?,
            reducer: match reducer.as_str() {
                "formaldehyde" => Reducer::Formaldehyde,
                "sugar" => Reducer::InvertSugar,
                _ => return Err(Fail::Code("invalid_setting")),
            },
            duration_s: minutes * 60.0,
            temperature_k: kelvin(*temperature_c),
        },
        Step::PhReadMirror { plate } => Operation::ReadMirror {
            plate: cell(plate)?,
        },
        Step::PhRecover {
            bath,
            iron_grams,
            minutes,
            temperature_c,
        } => Operation::RecoverSilverWithIron {
            bath: lot(bath)?,
            iron: photo_bench::IRON.to_owned(),
            iron_kg: kg(*iron_grams)?,
            duration_s: minutes * 60.0,
            temperature_k: kelvin(*temperature_c),
        },
        Step::DpStrip {
            bittern,
            bittern_grams,
            chlorine,
            chlorine_grams,
            water,
            water_grams,
            iron,
            iron_grams,
        } => Operation::StripBromine {
            bittern: lot(bittern)?,
            bittern_kg: kg(*bittern_grams)?,
            chlorine: lot(chlorine)?,
            chlorine_kg: kg(*chlorine_grams)?,
            water: lot(water)?,
            steam_kg: kg(*water_grams)?,
            iron: lot(iron)?,
            iron_kg: kg(*iron_grams)?,
            into: new("strip"),
        },
        Step::DpSalt { liquor, potash } => Operation::MakePotassiumBromide {
            liquor: lot(liquor)?,
            potash: lot(potash)?,
            into: new("kbr"),
        },
        Step::DpAssay { lot: name, grams } => Operation::AssayBromideSalt {
            lot: lot(name)?,
            sample_kg: kg(*grams)?,
        },
        Step::DpEmulsify {
            gelatin,
            gelatin_grams,
            bromide,
            bromide_grams,
            silver,
            silver_grams,
            water,
            water_grams,
            temperature_c,
        } => Operation::MakeEmulsion {
            gelatin: lot(gelatin)?,
            gelatin_kg: kg(*gelatin_grams)?,
            bromide: lot(bromide)?,
            bromide_kg: kg(*bromide_grams)?,
            silver: lot(silver)?,
            silver_kg: kg(*silver_grams)?,
            water: lot(water)?,
            water_kg: kg(*water_grams)?,
            temperature_k: kelvin(*temperature_c),
            into: new("emulsion"),
        },
        Step::DpRipen {
            emulsion,
            temperature_c,
            hours,
        } => Operation::RipenEmulsion {
            emulsion: cell(emulsion)?,
            temperature_k: kelvin(*temperature_c),
            duration_s: hours * 3600.0,
        },
        Step::DpWash {
            emulsion,
            water,
            water_grams,
            minutes,
        } => Operation::WashEmulsion {
            emulsion: cell(emulsion)?,
            water: lot(water)?,
            water_kg: kg(*water_grams)?,
            duration_s: minutes * 60.0,
            into: new("washings"),
        },
        Step::DpCoat { emulsion, grams } => Operation::CoatDryPlate {
            plate: new("dryplate"),
            emulsion: cell(emulsion)?,
            emulsion_kg: kg(*grams)?,
        },
        Step::SiFurnace {
            quartz,
            quartz_grams,
            carbon,
            carbon_grams,
            power_kw,
            hours,
            temperature_c,
        } => Operation::RunElectricFurnace {
            quartz: lot(quartz)?,
            quartz_kg: kg(*quartz_grams)?,
            carbon: lot(carbon)?,
            carbon_kg: kg(*carbon_grams)?,
            power_w: power_kw * 1000.0,
            duration_s: hours * 3600.0,
            operating_k: kelvin(*temperature_c),
            into: new("furnace"),
        },
        Step::SiAssay {
            sample,
            grams,
            lye_grams,
            minutes,
            temperature_c,
        } => Operation::AssaySilicon {
            sample: lot(sample)?,
            sample_kg: kg(*grams)?,
            lye: silicon_bench::LYE.to_owned(),
            lye_kg: kg(*lye_grams)?,
            duration_s: minutes * 60.0,
            temperature_k: kelvin(*temperature_c),
            into: new("assay"),
        },
        Step::SiChlorinate {
            sample,
            grams,
            chlorine,
            reagent_grams,
            temperature_c,
            minutes,
            trap_c,
        } => Operation::ChlorinateSilicon {
            sample: lot(sample)?,
            sample_kg: kg(*grams)?,
            reagent: if *chlorine {
                silicon_bench::CHLORINE
            } else {
                silicon_bench::HYDROGEN_CHLORIDE
            }
            .to_owned(),
            reagent_kg: kg(*reagent_grams)?,
            reactor_k: kelvin(*temperature_c),
            duration_s: minutes * 60.0,
            trap_k: kelvin(*trap_c),
            into: new("chloride"),
        },
        Step::SiRectify {
            feed,
            stages,
            reflux,
            power_kw,
            condenser_c,
            head_limits_c,
            hours,
        } => {
            if head_limits_c.is_empty() || head_limits_c.len() > 6 {
                return Err(Fail::Code("invalid_setting"));
            }
            Operation::RectifyChlorosilane {
                feed: lot(feed)?,
                stages: usize::try_from(*stages).map_err(|_| Fail::Code("invalid_setting"))?,
                reflux_ratio: *reflux,
                heater_w: power_kw * 1000.0,
                condenser_k: kelvin(*condenser_c),
                equilibrate_s: EQUILIBRATE_S,
                head_limits_k: head_limits_c.iter().map(|c| kelvin(*c)).collect(),
                max_duration_s: hours * 3600.0,
                into: new("column"),
            }
        }
        Step::SiAnalyse { lot: name, grams } => Operation::AnalyseChlorosilane {
            lot: lot(name)?,
            sample_kg: kg(*grams)?,
        },
        Step::CxWeigh { lot: name } => Operation::WeighCopperSample { lot: lot(name)? },
        Step::CxOxidize {
            plate,
            temperature_c,
            minutes,
            quench,
        } => Operation::OxidizeCopperPlate {
            plate: lot(plate)?,
            temperature_k: kelvin(*temperature_c),
            duration_s: minutes * 60.0,
            water_quench: *quench,
        },
        Step::CxPolish { plate } => Operation::PolishCopperPlate {
            plate: lot(plate)?,
            into: new("skin"),
        },
        Step::CxReduce {
            vitriol_ml,
            rochelle_ml,
            lye_ml,
            sugar_ml,
            temperature_c,
            minutes,
        } => Operation::ReduceCopperSolution {
            vitriol: copper_bench::VITRIOL_STOCK.to_owned(),
            vitriol_kg: liquid_kg(*vitriol_ml)?,
            rochelle: copper_bench::ROCHELLE_STOCK.to_owned(),
            rochelle_kg: liquid_kg(*rochelle_ml)?,
            lye: copper_bench::LYE_STOCK.to_owned(),
            lye_kg: liquid_kg(*lye_ml)?,
            sugar: copper_bench::SUGAR_STOCK.to_owned(),
            sugar_kg: liquid_kg(*sugar_ml)?,
            temperature_k: kelvin(*temperature_c),
            duration_s: minutes * 60.0,
            into: new("red"),
        },
        Step::CxFilter { slurry } => Operation::FilterCopperPrecipitate {
            slurry: lot(slurry)?,
            water: copper_bench::WATER_STOCK.to_owned(),
            water_kg: WASH_KG,
            into: new("filter"),
        },
        Step::CxTest {
            sample,
            reagent,
            water_ml,
        } => Operation::TestCopperPowder {
            sample: lot(sample)?,
            sample_kg: TEST_SAMPLE_KG,
            reagent: lot(reagent)?,
            reagent_kg: TEST_REAGENT_KG,
            water: copper_bench::WATER_STOCK.to_owned(),
            water_kg: liquid_kg(*water_ml)?,
            into: new("tube"),
        },
        Step::CxHydrogen {
            sample,
            grams,
            temperature_c,
        } => Operation::ReduceCopperInHydrogen {
            sample: lot(sample)?,
            sample_kg: kg(*grams)?,
            temperature_k: kelvin(*temperature_c),
            into: new("boat"),
        },
        Step::PvWash { stock, water_grams } => provision(S::Wash {
            stock: lot(stock)?,
            water: pv::WATER_STOCK.to_owned(),
            water_kg: amount(*water_grams)?,
            into: new("washings"),
        }),
        Step::PvLime {
            stock,
            lime,
            lime_grams,
            water_grams,
            temperature_c,
            days,
        } => provision(S::Lime {
            stock: lot(stock)?,
            lime: lot(lime)?,
            lime_kg: amount(*lime_grams)?,
            water: pv::WATER_STOCK.to_owned(),
            water_kg: amount(*water_grams)?,
            temperature_k: kelvin(*temperature_c),
            days: *days,
            into: new("limeliquor"),
        }),
        Step::PvDelime {
            stock,
            acid,
            acid_grams,
            water_grams,
        } => provision(S::Delime {
            stock: lot(stock)?,
            acid: lot(acid)?,
            acid_kg: amount(*acid_grams)?,
            water: pv::WATER_STOCK.to_owned(),
            water_kg: amount(*water_grams)?,
            into: new("delimed"),
        }),
        Step::PvDemineralise {
            bone,
            acid,
            acid_grams,
            water_grams,
            temperature_c,
            days,
        } => provision(S::Demineralise {
            bone: lot(bone)?,
            acid: lot(acid)?,
            acid_kg: amount(*acid_grams)?,
            water: pv::WATER_STOCK.to_owned(),
            water_kg: amount(*water_grams)?,
            temperature_k: kelvin(*temperature_c),
            days: *days,
            into: new("leach"),
        }),
        Step::PvPhosphate {
            leach,
            lime,
            lime_grams,
        } => provision(S::PrecipitatePhosphate {
            leach: lot(leach)?,
            lime: lot(lime)?,
            lime_kg: amount(*lime_grams)?,
            into: new("phosphate"),
        }),
        Step::PvBoil {
            stock,
            water_grams,
            temperature_c,
            hours,
        } => provision(S::Boil {
            stock: lot(stock)?,
            water: pv::WATER_STOCK.to_owned(),
            water_kg: amount(*water_grams)?,
            temperature_k: kelvin(*temperature_c),
            hours: *hours,
            into: new("liquor"),
        }),
        Step::PvBlend { first, second } => provision(S::Blend {
            first: lot(first)?,
            second: lot(second)?,
        }),
        Step::PvClarify {
            liquor,
            acid,
            acid_grams,
        } => provision(S::Clarify {
            liquor: lot(liquor)?,
            acid: lot(acid)?,
            acid_kg: amount(*acid_grams)?,
            into: new("cake"),
        }),
        Step::PvEvaporate {
            liquor,
            solids_percent,
            temperature_c,
        } => provision(S::Evaporate {
            liquor: lot(liquor)?,
            solids_fraction: solids_percent / 100.0,
            temperature_k: kelvin(*temperature_c),
        }),
        Step::PvDryGelatin {
            jelly,
            temperature_c,
        } => provision(S::DryGelatin {
            jelly: lot(jelly)?,
            air_k: kelvin(*temperature_c),
        }),
        Step::PvPack { sheets } => provision(S::PackPhotographic {
            sheets: lot(sheets)?,
            into: new("gelatin"),
        }),
        Step::PvRasp {
            tuber,
            tuber_grams,
            water_grams,
            fineness,
        } => provision(S::Rasp {
            tuber: lot(tuber)?,
            tuber_kg: amount(*tuber_grams)?,
            water: pv::WATER_STOCK.to_owned(),
            water_kg: amount(*water_grams)?,
            fineness: *fineness,
            into: new("rasp"),
        }),
        Step::PvSettle {
            milk,
            water_grams,
            hours,
            washings,
        } => provision(S::Settle {
            milk: lot(milk)?,
            water: pv::WATER_STOCK.to_owned(),
            water_kg: amount(*water_grams)?,
            hours: *hours,
            washings: *washings,
            into: new("settled"),
        }),
        Step::PvDryStarch {
            cake,
            temperature_c,
        } => provision(S::DryStarch {
            cake: lot(cake)?,
            air_k: kelvin(*temperature_c),
        }),
        Step::PvCure {
            food,
            food_grams,
            salt,
            salt_grams,
            liquid,
            liquid_grams,
            thickness_mm,
            temperature_c,
            days,
        } => provision(S::Cure {
            food: lot(food)?,
            food_kg: amount(*food_grams)?,
            salt: lot(salt)?,
            salt_kg: amount(*salt_grams)?,
            liquid: lot(liquid)?,
            liquid_kg: amount(*liquid_grams)?,
            thickness_m: thickness_mm * 1e-3,
            temperature_k: kelvin(*temperature_c),
            days: *days,
            into: new("cured"),
        }),
        Step::PvExamine { lot: id, test } => provision(S::Examine {
            lot: lot(id)?,
            test: *test,
        }),
    })
}

/// The action key of an operation (the result's heading and the work's name).
pub(super) fn op_action(op: &Operation) -> &'static str {
    match op {
        Operation::ObserveElectro { .. } => "adv_observe",
        Operation::DisassembleElectroCell { .. } => "adv_disassemble",
        Operation::HandOverLot { .. } => "bench_transfer",
        Operation::ReceiveLot { .. } => "adv_receive",
        Operation::PrepareAccumulatorAcid { .. } => "la_acid",
        Operation::PastePlate { .. } => "la_paste",
        Operation::AssembleAccumulator { .. }
        | Operation::AssembleDryCell { .. }
        | Operation::AssembleNickelIronCell { .. } => "adv_assemble",
        Operation::RunAccumulator {
            direction: Direction::Charge,
            ..
        }
        | Operation::RunNickelIronCell {
            direction: NickelIronDirection::Charge,
            ..
        } => "adv_charge",
        Operation::RunAccumulator { .. }
        | Operation::RunNickelIronCell { .. }
        | Operation::RunDryCell {
            load_ohm: Some(_), ..
        } => "adv_discharge",
        Operation::RunDryCell { .. } => "dc_rest",
        Operation::ReadAccumulatorHydrometer { .. } => "la_hydrometer",
        Operation::AssayAccumulatorAcid { .. } => "la_titrate",
        Operation::PrepareDryCellElectrolyte { .. } => "dc_liquid",
        Operation::AssayManganeseOre { .. } => "dc_assay",
        Operation::RoastNickelOre { .. } => "ni_roast",
        Operation::SmeltNickelMatte { .. } => "ni_smelt",
        Operation::RefineNickelMatte { .. } => "ni_refine",
        Operation::DeadRoastNickelMatte { .. } => "ni_dead_roast",
        Operation::ReduceNickelOxide { .. } => "ni_reduce",
        Operation::DissolveNickelOxide { .. } | Operation::PrecipitateNickelHydroxide { .. } => {
            "ni_hydroxide"
        }
        Operation::AssayNickelSample { .. } => "ni_assay",
        Operation::MixPhotoSolutions { .. } => "ph_mix",
        Operation::DissolveSilverInAcid { .. } => "ph_dissolve",
        Operation::CoatPhotoSheet { .. } => "ph_coat",
        Operation::ExposePhotoSheet { .. } => "ph_expose",
        Operation::ImmersePhotoSheet { .. } => "ph_immerse",
        Operation::ReadPhotoDensity { .. } => "ph_density",
        Operation::WeighPhotoSheet { .. } => "ph_weigh",
        Operation::MakeSilverMirror { .. } => "ph_mirror",
        Operation::ReadMirror { .. } => "ph_read_mirror",
        Operation::RecoverSilverWithIron { .. } => "ph_recover",
        Operation::StripBromine { .. } => "dp_strip",
        Operation::MakePotassiumBromide { .. } => "dp_salt",
        Operation::AssayBromideSalt { .. } => "dp_assay",
        Operation::MakeEmulsion { .. } => "dp_emulsify",
        Operation::RipenEmulsion { .. } => "dp_ripen",
        Operation::WashEmulsion { .. } => "dp_wash",
        Operation::CoatDryPlate { .. } => "dp_coat",
        Operation::RunElectricFurnace { .. } => "si_furnace",
        Operation::AssaySilicon { .. } => "si_assay",
        Operation::ChlorinateSilicon { reagent, .. } if reagent == silicon_bench::CHLORINE => {
            "si_chlorine"
        }
        Operation::ChlorinateSilicon { .. } => "si_hcl",
        Operation::RectifyChlorosilane { .. } => "si_rectify",
        Operation::AnalyseChlorosilane { .. } => "si_analyse",
        Operation::WeighCopperSample { .. } => "cx_weigh",
        Operation::OxidizeCopperPlate { .. } => "cx_oxidize",
        Operation::PolishCopperPlate { .. } => "cx_polish",
        Operation::ReduceCopperSolution { .. } => "cx_reduce",
        Operation::FilterCopperPrecipitate { .. } => "cx_filter",
        Operation::TestCopperPowder { .. } => "cx_test",
        Operation::ReduceCopperInHydrogen { .. } => "cx_hydrogen",
        Operation::Provision(step) => match step {
            S::Wash { .. } => "pv_wash",
            S::Lime { .. } => "pv_lime",
            S::Delime { .. } => "pv_delime",
            S::Demineralise { .. } => "pv_demineralise",
            S::PrecipitatePhosphate { .. } => "pv_phosphate",
            S::Boil { .. } => "pv_boil",
            S::Blend { .. } => "pv_blend",
            S::Clarify { .. } => "pv_clarify",
            S::Evaporate { .. } => "pv_evaporate",
            S::DryGelatin { .. } => "pv_dry_gelatin",
            S::PackPhotographic { .. } => "pv_pack",
            S::Rasp { .. } => "pv_rasp",
            S::Settle { .. } => "pv_settle",
            S::DryStarch { .. } => "pv_dry_starch",
            S::Cure { .. } => "pv_cure",
            S::Examine { .. } => "pv_examine",
        },
        _ => "adv_observe",
    }
}

fn step_action(step: &Step) -> &'static str {
    match step {
        Step::Observe { .. } => "adv_observe",
        Step::Disassemble { .. } => "adv_disassemble",
        Step::LaAcid { .. } => "la_acid",
        Step::LaPaste { .. } => "la_paste",
        Step::LaAssemble { .. } | Step::DcAssemble { .. } | Step::NiAssemble { .. } => {
            "adv_assemble"
        }
        Step::LaRun { charge: true, .. } | Step::NiRun { charge: true, .. } => "adv_charge",
        Step::LaRun { .. } | Step::NiRun { .. } | Step::DcRun { .. } => "adv_discharge",
        Step::DcRest { .. } => "dc_rest",
        Step::LaHydrometer { .. } => "la_hydrometer",
        Step::LaTitrate { .. } => "la_titrate",
        Step::DcLiquid { .. } => "dc_liquid",
        Step::DcAssay { .. } => "dc_assay",
        Step::NiRoast { .. } => "ni_roast",
        Step::NiSmelt { .. } => "ni_smelt",
        Step::NiRefine { .. } => "ni_refine",
        Step::NiDeadRoast { .. } => "ni_dead_roast",
        Step::NiReduce { .. } => "ni_reduce",
        Step::NiHydroxide { .. } => "ni_hydroxide",
        Step::NiAssay { .. } => "ni_assay",
        Step::PhMix { .. } => "ph_mix",
        Step::PhDissolve { .. } => "ph_dissolve",
        Step::PhCoat { .. } => "ph_coat",
        Step::PhExpose { .. } => "ph_expose",
        Step::PhImmerse { .. } => "ph_immerse",
        Step::PhDensity { .. } => "ph_density",
        Step::PhWeigh { .. } => "ph_weigh",
        Step::PhMirror { .. } => "ph_mirror",
        Step::PhReadMirror { .. } => "ph_read_mirror",
        Step::PhRecover { .. } => "ph_recover",
        Step::DpStrip { .. } => "dp_strip",
        Step::DpSalt { .. } => "dp_salt",
        Step::DpAssay { .. } => "dp_assay",
        Step::DpEmulsify { .. } => "dp_emulsify",
        Step::DpRipen { .. } => "dp_ripen",
        Step::DpWash { .. } => "dp_wash",
        Step::DpCoat { .. } => "dp_coat",
        Step::SiFurnace { .. } => "si_furnace",
        Step::SiAssay { .. } => "si_assay",
        Step::SiChlorinate { chlorine: true, .. } => "si_chlorine",
        Step::SiChlorinate { .. } => "si_hcl",
        Step::SiRectify { .. } => "si_rectify",
        Step::SiAnalyse { .. } => "si_analyse",
        Step::CxWeigh { .. } => "cx_weigh",
        Step::CxOxidize { .. } => "cx_oxidize",
        Step::CxPolish { .. } => "cx_polish",
        Step::CxReduce { .. } => "cx_reduce",
        Step::CxFilter { .. } => "cx_filter",
        Step::CxTest { .. } => "cx_test",
        Step::CxHydrogen { .. } => "cx_hydrogen",
        Step::PvWash { .. } => "pv_wash",
        Step::PvLime { .. } => "pv_lime",
        Step::PvDelime { .. } => "pv_delime",
        Step::PvDemineralise { .. } => "pv_demineralise",
        Step::PvPhosphate { .. } => "pv_phosphate",
        Step::PvBoil { .. } => "pv_boil",
        Step::PvBlend { .. } => "pv_blend",
        Step::PvClarify { .. } => "pv_clarify",
        Step::PvEvaporate { .. } => "pv_evaporate",
        Step::PvDryGelatin { .. } => "pv_dry_gelatin",
        Step::PvPack { .. } => "pv_pack",
        Step::PvRasp { .. } => "pv_rasp",
        Step::PvSettle { .. } => "pv_settle",
        Step::PvDryStarch { .. } => "pv_dry_starch",
        Step::PvCure { .. } => "pv_cure",
        Step::PvExamine { .. } => "pv_examine",
    }
}

/// The actions that make or move things; a draft takes its name from the
/// first run, furnace or analysis in it, else from its first step.
const PREPARATIONS: [&str; 11] = [
    "adv_observe",
    "adv_disassemble",
    "adv_assemble",
    "la_acid",
    "la_paste",
    "dc_liquid",
    "ph_mix",
    "ph_dissolve",
    "ph_weigh",
    "cx_weigh",
    "pv_examine",
];

pub(super) fn draft_action(steps: &[Step]) -> &'static str {
    steps
        .iter()
        .map(step_action)
        .find(|action| !PREPARATIONS.contains(action))
        .or_else(|| steps.first().map(step_action))
        .unwrap_or("adv_observe")
}
