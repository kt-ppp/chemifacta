//! PET1c petroleum bench: bring in crude oil, oil shale and cannel coal and
//! the player's own chamber acid from a region; retort the rock; distil at the rows of the historical yield
//! tables; treat distillates with the bench's chamber acid and a caustic soda
//! wash; chill and press paraffin from heavy oil; try lamp oil on the fire
//! tester; weigh, take gravities and look (docs/process/PET1c.md).
//!
//! All chemistry is `chemifacta_core::petroleum_refining`. Oils and bench
//! chemicals are [`Bench::petroleum_lots`], rock is
//! [`Bench::petroleum_rocks`] and spent shale a metallurgy lot in
//! [`Bench::lots`]. Still gas, retort gas and burnt samples leave to the
//! room. True compositions stay in `Warning::Petroleum`, which `player_view`
//! redacts; the player sees the balance, hydrometer and fire tester readings
//! and what is seen. Every operation is first planned without touching the
//! bench, and the same plan gives [`operation_seconds`]. This crate holds no
//! display text; refusals are `petroleum:<code>`.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    metallurgy::lot::Lot,
    organic_still::data as organic_data,
    petroleum_refining::{
        self as pr, Cut, OilOrigin, PetroleumLot, PetroleumSample, RefineError, RockGround,
        RockSample, data,
        distill::{self, DistillRun, DistillSettings},
        lamp::{self, FireTest},
        retort::{self, RetortRun},
        stock,
        treat::{self, AcidWash, Pressing, SodaWash},
        view,
    },
};
use serde::{Deserialize, Serialize};

use crate::{Lab, LabError, model::*};

/// Manifest tag of the PET1c petroleum bench (replay selects it).
pub const MODEL_TAG: &str = "PET1c-petroleum-bench-Redwood1913-Peckham1885-Bell1923";

// Bench IDs (opaque; display names are catalog entries).
pub const CRUDE_PARAFFINIC: &str = "petroleum-crude-paraffinic";
pub const CRUDE_NAPHTHENIC: &str = "petroleum-crude-naphthenic";
pub const CRUDE_SOUR: &str = "petroleum-crude-sour";
pub const ROCK_SHALE: &str = "petroleum-rock-shale";
pub const ROCK_CANNEL: &str = "petroleum-rock-cannel";
/// The bench's lead-chamber acid.
pub const ACID: &str = "petroleum-acid";
pub const SODA: &str = "petroleum-soda";
pub const WATER: &str = "petroleum-water";
pub const BALANCE: &str = "petroleum-balance";
pub const THERMOMETER: &str = "petroleum-thermometer";
pub const HYDROMETER: &str = "petroleum-hydrometer";
pub const FIRE_TESTER: &str = "petroleum-fire-tester";

/// Backend truth of a petroleum bench operation (redacted from the player).
/// Exchanges are elements (mol) and unresolved mineral (kg) the bench took
/// from (+) or gave to (-) the outside.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PetroleumEvaluation {
    Receive {
        sample: Box<PetroleumSample>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Pour {
        mass_kg: f64,
        duration_s: f64,
    },
    Retort {
        run: Box<RetortRun>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    Distill {
        charge_kg: f64,
        settings: DistillSettings,
        run: Box<DistillRun>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    AcidWash {
        run: Box<AcidWash>,
        duration_s: f64,
    },
    SodaWash {
        run: Box<SodaWash>,
        duration_s: f64,
    },
    Press {
        temperature_k: f64,
        run: Box<Pressing>,
        duration_s: f64,
    },
    FireTest {
        run: Box<FireTest>,
        duration_s: f64,
        atmosphere_exchange_mol: BTreeMap<String, f64>,
    },
    /// Weighing, a gravity reading or looking.
    Look {
        duration_s: f64,
    },
}

impl PetroleumEvaluation {
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        match self {
            Self::Receive {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Retort {
                atmosphere_exchange_mol,
                ..
            }
            | Self::Distill {
                atmosphere_exchange_mol,
                ..
            }
            | Self::FireTest {
                atmosphere_exchange_mol,
                ..
            } => atmosphere_exchange_mol.clone(),
            _ => BTreeMap::new(),
        }
    }

    /// Burner heat of a still or retort run, J (for fuel accounting).
    pub fn burner_j(&self) -> f64 {
        match self {
            Self::Retort { run, .. } => run.heat.burner_j,
            Self::Distill { run, .. } => run.heat.burner_j,
            _ => 0.0,
        }
    }
}

/// What is seen of a lot or rock: codes the screen words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PetroleumObservation {
    pub codes: Vec<String>,
}

pub(crate) fn pet(e: RefineError) -> LabError {
    match e {
        RefineError::Refused(code) => refusal(code),
        RefineError::Data(m) | RefineError::Balance(m) => LabError::Chemistry(m),
    }
}

fn refusal(code: &str) -> LabError {
    LabError::Invalid(format!("petroleum:{code}"))
}

/// The refusal code of a petroleum bench error, for the screen.
pub fn refusal_code(e: &LabError) -> Option<&str> {
    match e {
        LabError::Invalid(m) => m.strip_prefix("petroleum:"),
        _ => None,
    }
}

fn elements() -> Result<ElementTable, LabError> {
    ElementTable::builtin().map_err(|e| LabError::Chemistry(e.to_string()))
}

fn settings() -> Result<&'static data::Settings, LabError> {
    data::settings().map_err(pet)
}

/// Earlier data versions whose records this build replays: PET1d and PET1e
/// added tables and settings that the bench operations of those times do not
/// read. Replay still checks every step's result and the final state.
const EARLIER_DATA: [&str; 2] = [
    "PET1c-data-fnv1a64:9614db8cce90d198", // PET1c.1
    "PET1c-data-fnv1a64:0142a9e467ae3278", // PET1d
];

/// Whether `recorded` differs from `current` only in an earlier petroleum
/// data version; if so the bench keeps the record's manifest.
pub(crate) fn adopt_earlier_data(current: &mut ModelManifest, recorded: &ModelManifest) -> bool {
    let tag = data_fingerprint();
    let same = recorded.model_version == current.model_version
        && recorded.core_data_fingerprint == current.core_data_fingerprint
        && recorded.models.len() == current.models.len()
        && current
            .models
            .iter()
            .zip(&recorded.models)
            .all(|(now, then)| {
                now == then || (*now == tag && EARLIER_DATA.contains(&then.as_str()))
            });
    if same {
        current.clone_from(recorded);
    }
    same
}

/// FNV-1a of the PET1c data (change detector for the replay manifest).
pub(crate) fn data_fingerprint() -> String {
    let bytes = [data::TABLES_SOURCE, data::SETTINGS_SOURCE].concat();
    let hash = bytes.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("PET1c-data-fnv1a64:{hash:016x}")
}

/// The bench's provisional rock of an organic bed.
pub fn bench_rock(kind: OilOrigin, kg: f64) -> Result<RockSample, LabError> {
    let stock = &settings()?.bench;
    let (rock, origin) = match kind {
        OilOrigin::Shale => (&stock.shale, ROCK_SHALE),
        OilOrigin::Cannel => (&stock.cannel, ROCK_CANNEL),
        _ => return Err(refusal("not_rock")),
    };
    let ground = RockGround {
        kind,
        oil_l_per_t: rock.oil_l_per_t.round() as u32,
        ammonium_sulfate_g_per_t: rock.ammonium_sulfate_g_per_t.round() as u32,
    };
    RockSample::new(ground, origin, kg, rock.mineral_fraction, &rock.organic).map_err(pet)
}

/// The standard petroleum bench [provisional stocks]: a can of each of
/// PET1b's crude families, oil shale and cannel coal, the lead-chamber acid,
/// the soda wash, water, and a balance, a thermometer, a hydrometer and a
/// fire tester.
pub fn standard_bench() -> Result<Bench, LabError> {
    let all = settings()?;
    let stocks = &all.bench;
    let mut bench = Bench::default();
    for (id, origin, fractions) in [
        (CRUDE_PARAFFINIC, OilOrigin::Paraffinic, &stocks.paraffinic),
        (CRUDE_NAPHTHENIC, OilOrigin::Naphthenic, &stocks.naphthenic),
        (CRUDE_SOUR, OilOrigin::SourHeavy, &stocks.sour_heavy),
    ] {
        bench.petroleum_lots.insert(
            id.into(),
            stock::crude_lot(origin, stocks.crude_kg, fractions).map_err(pet)?,
        );
    }
    bench.petroleum_rocks.insert(
        ROCK_SHALE.into(),
        bench_rock(OilOrigin::Shale, stocks.shale_kg)?,
    );
    bench.petroleum_rocks.insert(
        ROCK_CANNEL.into(),
        bench_rock(OilOrigin::Cannel, stocks.cannel_kg)?,
    );
    bench.petroleum_lots.insert(
        ACID.into(),
        stock::acid_lot(stocks.acid_kg, stocks.acid_mass_fraction),
    );
    bench.petroleum_lots.insert(
        SODA.into(),
        stock::soda_lot(stocks.soda_kg, all.treatment.soda_mass_fraction),
    );
    bench
        .petroleum_lots
        .insert(WATER.into(), stock::water_lot(stocks.water_kg));
    // Scenario instrument assumptions [provisional]: a 10 mg balance, a
    // 0.1 K thermometer, the ORG1c hydrometer, and a fire tester read in
    // whole degrees Fahrenheit.
    let hydrometer = &organic_data::settings()
        .map_err(crate::organic::still)?
        .strength;
    let (fire_resolution, fire_half) = lamp::fire_test_reading_k().map_err(pet)?;
    for (id, kind, resolution, half) in [
        (BALANCE, InstrumentKind::Balance, 1e-5, 1e-5),
        (THERMOMETER, InstrumentKind::Thermometer, 0.1, 0.1),
        (
            HYDROMETER,
            InstrumentKind::Hydrometer,
            hydrometer.resolution,
            hydrometer.random_half_width,
        ),
        (
            FIRE_TESTER,
            InstrumentKind::Thermometer,
            fire_resolution,
            fire_half,
        ),
    ] {
        bench.instruments.insert(
            id.into(),
            Instrument {
                kind,
                resolution,
                random_half_width: half,
                systematic_bias: 0.0,
                calibration: Calibration::Calibrated,
                uncalibrated_bias: 0.0,
            },
        );
    }
    Ok(bench)
}

/// A fresh standard petroleum bench.
pub fn petroleum_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_petroleum(standard_bench()?, seed)
}

// ------------------------------------------------------------- planning

/// What an operation will do to the bench, worked out without touching it.
struct Plan {
    oils: Vec<(String, Option<PetroleumLot>)>,
    rocks: Vec<(String, Option<RockSample>)>,
    lots: Vec<(String, Lot)>,
    /// Containers to weigh afterwards.
    weigh: Vec<String>,
    /// `(truth, unit, container, instrument)` read afterwards.
    reading: Option<(f64, Unit, String, &'static str)>,
    seen: Option<(String, Vec<&'static str>)>,
    evaluation: PetroleumEvaluation,
    duration_s: f64,
}

impl Plan {
    fn new(duration_s: f64, evaluation: PetroleumEvaluation) -> Self {
        Self {
            oils: Vec::new(),
            rocks: Vec::new(),
            lots: Vec::new(),
            weigh: Vec::new(),
            reading: None,
            seen: None,
            evaluation,
            duration_s,
        }
    }
    fn look(duration_s: f64) -> Self {
        Self::new(duration_s, PetroleumEvaluation::Look { duration_s })
    }
    /// Keep what is left of a lot, or free its container.
    fn keep(&mut self, id: &str, rest: PetroleumLot) {
        self.oils
            .push((id.into(), (!rest.is_empty()).then_some(rest)));
    }
    fn put(&mut self, id: &str, lot: PetroleumLot) {
        self.oils.push((id.into(), Some(lot)));
        self.weigh.push(id.into());
    }
}

fn used(b: &Bench, id: &str) -> bool {
    b.petroleum_lots.contains_key(id)
        || b.petroleum_rocks.contains_key(id)
        || b.lots.contains_key(id)
        || b.organic_lots.contains_key(id)
        || b.vessels.contains_key(id)
        || b.dye_samples.contains_key(id)
        || b.pressure_gases.contains_key(id)
}

/// The containers products go into: named, different, and empty (or emptied
/// by this operation: `freed`).
fn empty(b: &Bench, ids: &[&str], freed: &[&str]) -> Result<(), LabError> {
    for (i, id) in ids.iter().enumerate() {
        if id.is_empty() || ids[..i].contains(id) {
            return Err(refusal("same_container"));
        }
        if used(b, id) && !freed.contains(id) {
            return Err(refusal("container_busy"));
        }
    }
    Ok(())
}

fn oil<'a>(b: &'a Bench, id: &str) -> Result<&'a PetroleumLot, LabError> {
    b.petroleum_lots
        .get(id)
        .ok_or_else(|| LabError::MissingVessel(id.into()))
}

/// What is left in `source` after taking, and the freed IDs.
fn freed<'a>(rest: &PetroleumLot, source: &'a str) -> Vec<&'a str> {
    if rest.is_empty() {
        vec![source]
    } else {
        Vec::new()
    }
}

fn exchange(
    given: &[&PetroleumLot],
    solids: &[&Lot],
    sign: f64,
    table: &ElementTable,
) -> Result<BTreeMap<String, f64>, LabError> {
    Ok(pr::totals(given, solids, table)
        .map_err(pet)?
        .into_iter()
        .map(|(k, v)| (k, sign * v))
        .collect())
}

fn unrefined(lot: &PetroleumLot) -> bool {
    lot.parts.iter().any(|p| p.cut == Cut::Gas)
}

/// What pouring `taken` onto `onto` makes. Oils mix with oils (a crude only
/// with more of the same record); a chemical only with more of itself.
fn mix(onto: &PetroleumLot, taken: PetroleumLot) -> Result<PetroleumLot, LabError> {
    let oils = !onto.parts.is_empty() && !taken.parts.is_empty();
    let chemicals = onto.parts.is_empty() && taken.parts.is_empty();
    if chemicals && onto.record != taken.record {
        return Err(refusal("mix_chemicals"));
    }
    if !oils && !chemicals {
        return Err(refusal("mix_chemicals"));
    }
    if oils
        && (unrefined(onto) || unrefined(&taken))
        && !(unrefined(onto) && unrefined(&taken) && onto.record == taken.record)
    {
        return Err(refusal("mix_unrefined"));
    }
    let same = onto.record == taken.record;
    let mut mixed = onto.clone();
    mixed.merge(taken);
    if !same {
        mixed.record = distill::record_of(&mixed);
    }
    Ok(mixed)
}

fn plan(b: &Bench, op: &Operation) -> Result<Plan, LabError> {
    let table = elements()?;
    let all = settings()?;
    let time = &all.time;
    match op {
        Operation::ReceivePetroleum { to, sample } => {
            empty(b, &[to], &[])?;
            let (lot, rock) = match sample.as_ref() {
                PetroleumSample::Crude {
                    origin,
                    mass_kg,
                    fractions,
                } => (
                    Some(stock::crude_lot(*origin, *mass_kg, fractions).map_err(pet)?),
                    None,
                ),
                PetroleumSample::Acid { h2so4_kg, water_kg } => {
                    let kg = h2so4_kg + water_kg;
                    if !(*h2so4_kg > 0.0 && *water_kg >= 0.0 && kg.is_finite()) {
                        return Err(refusal("composition"));
                    }
                    (Some(stock::acid_lot(kg, h2so4_kg / kg)), None)
                }
                PetroleumSample::Rock(rock) => {
                    rock.validate(&table).map_err(pet)?;
                    if rock.mass_kg(&table).map_err(pet)? <= 0.0 {
                        return Err(refusal("short"));
                    }
                    (None, Some(RockSample::clone(rock)))
                }
            };
            let received = match (&lot, &rock) {
                (Some(lot), _) => exchange(&[lot], &[], 1.0, &table)?,
                (_, Some(rock)) => exchange(&[], &[&rock.lot], 1.0, &table)?,
                _ => BTreeMap::new(),
            };
            let mut p = Plan::new(
                time.prepare_s,
                PetroleumEvaluation::Receive {
                    sample: sample.clone(),
                    duration_s: time.prepare_s,
                    atmosphere_exchange_mol: received,
                },
            );
            if let Some(lot) = lot {
                p.put(to, lot);
            }
            if let Some(rock) = rock {
                p.rocks.push((to.clone(), Some(rock)));
                p.weigh.push(to.clone());
            }
            Ok(p)
        }
        Operation::PourPetroleum { from, to, mass_kg } => {
            if from == to || to.is_empty() {
                return Err(refusal("same_container"));
            }
            if used(b, to) && !b.petroleum_lots.contains_key(to) {
                return Err(refusal("container_busy"));
            }
            let (taken, rest) = oil(b, from)?.take_kg(*mass_kg).map_err(pet)?;
            let poured = taken.mass_kg();
            let mixed = match b.petroleum_lots.get(to) {
                Some(onto) => mix(onto, taken)?,
                None => taken,
            };
            let mut p = Plan::new(
                time.prepare_s,
                PetroleumEvaluation::Pour {
                    mass_kg: poured,
                    duration_s: time.prepare_s,
                },
            );
            p.keep(from, rest);
            p.oils.push((to.clone(), Some(mixed)));
            // The balance reads what was poured.
            p.reading = Some((poured, Unit::Kilogram, to.clone(), BALANCE));
            Ok(p)
        }
        Operation::WeighPetroleum { lot } => {
            let kg = if let Some(x) = b.petroleum_lots.get(lot) {
                x.mass_kg()
            } else if let Some(x) = b.petroleum_rocks.get(lot) {
                x.mass_kg(&table).map_err(pet)?
            } else if let Some(x) = b.lots.get(lot) {
                x.mass_kg(&table).map_err(crate::metallurgy::met)?
            } else {
                return Err(LabError::MissingVessel(lot.clone()));
            };
            if !b.instruments.contains_key(BALANCE) {
                return Err(LabError::MissingEquipment(BALANCE.into()));
            }
            let mut p = Plan::look(time.weigh_s);
            p.reading = Some((kg, Unit::Kilogram, lot.clone(), BALANCE));
            Ok(p)
        }
        Operation::RetortShale {
            rock,
            charge_kg,
            water,
            oil_to,
            liquor_to,
            spent_to,
        } => {
            let source = b
                .petroleum_rocks
                .get(rock)
                .ok_or_else(|| LabError::MissingVessel(rock.clone()))?;
            let (charge, rest) = source.take_kg(*charge_kg, &table).map_err(pet)?;
            let steam = oil(b, water)?;
            let run = retort::retort(&charge, steam).map_err(pet)?;
            let rock_left = rest.mass_kg(&table).map_err(pet)? > 1e-9;
            let mut free = freed(&run.water_left, water);
            if !rock_left {
                free.push(rock);
            }
            empty(b, &[oil_to, liquor_to, spent_to], &free)?;
            let duration_s = retort::retort_seconds().map_err(pet)?;
            let mut p = Plan::new(
                duration_s,
                PetroleumEvaluation::Retort {
                    atmosphere_exchange_mol: exchange(&[&run.vent], &[], -1.0, &table)?,
                    run: Box::new(run.clone()),
                    duration_s,
                },
            );
            p.rocks
                .push((rock.clone(), rock_left.then_some(rest.clone())));
            p.keep(water, run.water_left);
            p.put(oil_to, run.oil);
            p.put(liquor_to, run.liquor);
            p.lots.push((spent_to.clone(), run.spent));
            p.weigh.push(spent_to.clone());
            Ok(p)
        }
        Operation::DistillPetroleum {
            source,
            charge_kg,
            cuts,
            receivers,
            residue,
            slow,
        } => {
            if receivers.len() != cuts.len() {
                return Err(refusal("receivers"));
            }
            let (charge, rest) = oil(b, source)?.take_kg(*charge_kg).map_err(pet)?;
            let still_settings = DistillSettings {
                cuts: cuts.clone(),
                slow: *slow,
            };
            let run = distill::distill(&charge, &still_settings).map_err(pet)?;
            let ids: Vec<&str> = receivers
                .iter()
                .map(String::as_str)
                .chain(std::iter::once(residue.as_str()))
                .collect();
            empty(b, &ids, &freed(&rest, source))?;
            let duration_s = distill::run_seconds(&run).map_err(pet)?;
            let vent: Vec<&PetroleumLot> = run.vent.iter().collect();
            let mut p = Plan::new(
                duration_s,
                PetroleumEvaluation::Distill {
                    charge_kg: charge.mass_kg(),
                    settings: still_settings,
                    atmosphere_exchange_mol: exchange(&vent, &[], -1.0, &table)?,
                    run: Box::new(run.clone()),
                    duration_s,
                },
            );
            p.keep(source, rest);
            for (id, lot) in receivers.iter().zip(run.receivers) {
                p.put(id, lot);
            }
            if let Some(lot) = run.residue {
                p.put(residue, lot);
            }
            Ok(p)
        }
        Operation::WashOilAcid {
            oil: id,
            acid,
            acid_kg,
            sludge_to,
        } => {
            if id == acid {
                return Err(refusal("same_container"));
            }
            let run = treat::wash_acid(oil(b, id)?, oil(b, acid)?, *acid_kg).map_err(pet)?;
            empty(b, &[sludge_to], &freed(&run.acid_left, acid))?;
            let duration_s = treat::acid_seconds().map_err(pet)?;
            let mut p = Plan::new(
                duration_s,
                PetroleumEvaluation::AcidWash {
                    run: Box::new(run.clone()),
                    duration_s,
                },
            );
            p.keep(acid, run.acid_left);
            p.put(id, run.oil);
            p.put(sludge_to, run.sludge);
            Ok(p)
        }
        Operation::WashOilSoda {
            oil: id,
            soda,
            soda_kg,
            spent_to,
        } => {
            if id == soda {
                return Err(refusal("same_container"));
            }
            let run = treat::wash_soda(oil(b, id)?, oil(b, soda)?, *soda_kg).map_err(pet)?;
            empty(b, &[spent_to], &freed(&run.soda_left, soda))?;
            let duration_s = treat::soda_seconds().map_err(pet)?;
            let mut p = Plan::new(
                duration_s,
                PetroleumEvaluation::SodaWash {
                    run: Box::new(run.clone()),
                    duration_s,
                },
            );
            p.keep(soda, run.soda_left);
            p.put(id, run.oil);
            p.put(spent_to, run.spent);
            Ok(p)
        }
        Operation::PressParaffin {
            oil: id,
            temperature_k,
            wax_to,
            oil_to,
        } => {
            let run = treat::press(oil(b, id)?, *temperature_k).map_err(pet)?;
            empty(b, &[wax_to, oil_to], &[id])?;
            let duration_s = treat::press_seconds().map_err(pet)?;
            let mut p = Plan::new(
                duration_s,
                PetroleumEvaluation::Press {
                    temperature_k: *temperature_k,
                    run: Box::new(run.clone()),
                    duration_s,
                },
            );
            p.oils.push((id.clone(), None));
            p.put(wax_to, run.scale);
            p.put(oil_to, run.oil);
            Ok(p)
        }
        Operation::FireTestOil { oil: id } => {
            let run = lamp::fire_test(oil(b, id)?).map_err(pet)?;
            if !b.instruments.contains_key(FIRE_TESTER) {
                return Err(LabError::MissingEquipment(FIRE_TESTER.into()));
            }
            let duration_s = time.fire_test_s;
            let mut p = Plan::new(
                duration_s,
                PetroleumEvaluation::FireTest {
                    atmosphere_exchange_mol: exchange(&[&run.burnt], &[], -1.0, &table)?,
                    run: Box::new(run.clone()),
                    duration_s,
                },
            );
            p.reading = Some((run.burning_point_k, Unit::Kelvin, id.clone(), FIRE_TESTER));
            p.keep(id, run.rest);
            Ok(p)
        }
        Operation::MeasureOilGravity { lot } => {
            let gravity = lamp::specific_gravity(oil(b, lot)?).map_err(pet)?;
            if !b.instruments.contains_key(HYDROMETER) {
                return Err(LabError::MissingEquipment(HYDROMETER.into()));
            }
            let mut p = Plan::look(time.gravity_s);
            p.reading = Some((gravity, Unit::SpecificGravity, lot.clone(), HYDROMETER));
            Ok(p)
        }
        Operation::ObservePetroleum { lot } => {
            let codes = if let Some(x) = b.petroleum_lots.get(lot) {
                view::observe(x)
            } else if let Some(x) = b.petroleum_rocks.get(lot) {
                view::observe_rock(&x.lot.material)
            } else {
                match b.lots.get(lot) {
                    Some(x) if x.material == retort::SPENT_SHALE_RECORD => {
                        view::observe_rock(&x.material)
                    }
                    _ => return Err(LabError::MissingVessel(lot.clone())),
                }
            };
            let mut p = Plan::look(time.observe_s);
            p.seen = Some((lot.clone(), codes));
            Ok(p)
        }
        _ => Err(LabError::Invalid("not a petroleum bench operation".into())),
    }
}

/// Time an operation needs on the petroleum bench, s (the same value is added
/// to the bench clock). `None` for other operations and for an operation the
/// bench would refuse.
pub fn operation_seconds(bench: &Bench, op: &Operation) -> Option<f64> {
    plan(bench, op).ok().map(|p| p.duration_s)
}

impl Lab {
    /// PET1c apparatus: oil lots, rock samples and spent shale.
    pub fn new_petroleum(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_brine(bench, seed)?;
        lab.petroleum_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-10-petroleum".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        lab.validate(&lab.state)?;
        Ok(lab)
    }

    /// One of the petroleum bench operations.
    pub(crate) fn apply_petroleum(
        &self,
        b: &mut Bench,
        op: &Operation,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.petroleum_mode {
            return Err(LabError::Invalid(
                "use Lab::new_petroleum for the petroleum apparatus".into(),
            ));
        }
        let plan = plan(b, op)?;
        for (id, lot) in plan.oils {
            match lot {
                Some(lot) => b.petroleum_lots.insert(id, lot),
                None => b.petroleum_lots.remove(&id),
            };
        }
        for (id, rock) in plan.rocks {
            match rock {
                Some(rock) => b.petroleum_rocks.insert(id, rock),
                None => b.petroleum_rocks.remove(&id),
            };
        }
        b.lots.extend(plan.lots);
        r.warnings
            .push(Warning::Petroleum(Box::new(plan.evaluation)));
        self.advance(b, plan.duration_s)?;
        let table = &self.chemistry.elements;
        for id in &plan.weigh {
            let kg = if let Some(x) = b.petroleum_lots.get(id) {
                x.mass_kg()
            } else if let Some(x) = b.petroleum_rocks.get(id) {
                x.mass_kg(table).map_err(pet)?
            } else if let Some(x) = b.lots.get(id) {
                x.mass_kg(table).map_err(crate::metallurgy::met)?
            } else {
                continue;
            };
            read(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        if let Some((truth, unit, id, instrument)) = plan.reading {
            read(b, truth, unit, &id, instrument, r, rng)?;
        }
        if let Some((vessel, codes)) = plan.seen {
            r.observations.push(Observation {
                vessel,
                kind: ObservationKind::Petroleum(PetroleumObservation {
                    codes: codes.into_iter().map(str::to_owned).collect(),
                }),
            });
        }
        Ok(())
    }
}

/// A reading of a bench instrument (nothing without the instrument).
fn read(
    b: &Bench,
    truth: f64,
    unit: Unit,
    vessel: &str,
    instrument: &str,
    r: &mut StepResult,
    rng: &mut u64,
) -> Result<(), LabError> {
    if let Some(i) = b.instruments.get(instrument) {
        r.measurements.push(crate::instruments::measure(
            truth,
            unit,
            vessel,
            instrument,
            b.elapsed_s,
            i,
            rng,
        )?);
    }
    Ok(())
}
