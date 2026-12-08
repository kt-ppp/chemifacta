//! FERM3 the provisions bench (`chemifacta_core::provisions`): glue and gelatin, tuber starch,
//! and salting and pickling, on the dry-plate bench, so that a gelatin made here can be tried
//! in an emulsion.
//!
//! A step that works on a charge keeps it in its container and draws what leaves it into
//! `into`. Steam and gas go out of the room (their elements are in the evaluation). Looks and
//! test signs are shown; compositions stay in the backend evaluation.

use std::collections::BTreeMap;

use chemifacta_core::{
    element::ElementTable,
    fermentation::{Tables, works as ferm},
    metallurgy::lot::{Component, Lot},
    photo::species::GELATIN as PHOTO_GELATIN,
    provisions::{
        self, ProvisionError, Stock, gelatin, preserve, settings, starch,
        view::{self, Test},
    },
};
use serde::{Deserialize, Serialize};

use crate::{
    Lab, LabError,
    electro::{
        BALANCE, ElectroEvaluation, ElectroObservation, check_cell_or_lot_empty, core, reading,
        take_lot_portions,
    },
    model::*,
};

/// Manifest tag of the FERM3 bench (replay selects it before the dry-plate tag).
pub const MODEL_TAG: &str = "FERM3-provisions-Bogue1922-USDA";

pub const HIDE_STOCK: &str = "pv-hide";
pub const BONE_STOCK: &str = "pv-bone";
pub const LIME_STOCK: &str = "pv-lime";
pub const ACID_STOCK: &str = "pv-acid";
pub const PHOSPHORIC_STOCK: &str = "pv-phosphoric";
pub const WATER_STOCK: &str = "pv-water";
pub const TUBER_STOCK: &str = "pv-tuber";
pub const ROOT_STOCK: &str = "pv-root";
pub const MEAT_STOCK: &str = "pv-meat";
pub const COMMON_SALT_STOCK: &str = "pv-common-salt";
pub const PURE_SALT_STOCK: &str = "pv-pure-salt";
pub const VINEGAR_STOCK: &str = "pv-vinegar";

pub const JELLY_TESTER: &str = "pv-jelly-tester";
pub const ASH_ASSAY: &str = "pv-ash";
pub const MOISTURE_BALANCE: &str = "pv-moisture";
pub const SALT_ASSAY: &str = "pv-salt-assay";
pub const ACID_ASSAY: &str = "pv-acid-assay";
pub const HYGROMETER: &str = "pv-hygrometer";

/// A step of the provisions bench.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ProvisionStep {
    /// Wash a charge of glue stock; the washings go to `into`.
    Wash {
        stock: String,
        water: String,
        water_kg: f64,
        into: String,
    },
    /// Soak the stock in milk of lime; the spent lime liquor goes to `into`.
    Lime {
        stock: String,
        lime: String,
        lime_kg: f64,
        water: String,
        water_kg: f64,
        temperature_k: f64,
        days: f64,
        into: String,
    },
    /// Neutralise the lime with dilute acid and wash; the washings go to `into`.
    Delime {
        stock: String,
        acid: String,
        acid_kg: f64,
        water: String,
        water_kg: f64,
        into: String,
    },
    /// Soak bones in dilute hydrochloric acid until ossein is left; the leach goes to `into`.
    Demineralise {
        bone: String,
        acid: String,
        acid_kg: f64,
        water: String,
        water_kg: f64,
        temperature_k: f64,
        days: f64,
        into: String,
    },
    /// Throw the phosphate down from the bone leach with lime; the precipitate goes to `into`.
    PrecipitatePhosphate {
        leach: String,
        lime: String,
        lime_kg: f64,
        into: String,
    },
    /// One boiling run; the liquor goes to `into`.
    Boil {
        stock: String,
        water: String,
        water_kg: f64,
        temperature_k: f64,
        hours: f64,
        into: String,
    },
    /// Pour the liquor `second` into `first`.
    Blend { first: String, second: String },
    /// Strain through paper pulp, with or without phosphoric acid (0 kg); the cake goes to
    /// `into`.
    Clarify {
        liquor: String,
        acid: String,
        acid_kg: f64,
        into: String,
    },
    /// Boil the liquor down in the vacuum pan.
    Evaporate {
        liquor: String,
        solids_fraction: f64,
        temperature_k: f64,
    },
    /// Set the jelly, cut it and dry the sheets.
    DryGelatin { jelly: String, air_k: f64 },
    /// Pack sheets that meet the plate maker's standard as photographic gelatin into `into`.
    PackPhotographic { sheets: String, into: String },
    /// Rasp tubers and wash the starch through the screen: `<into>-milk` and `<into>-pulp`.
    Rasp {
        tuber: String,
        tuber_kg: f64,
        water: String,
        water_kg: f64,
        fineness: f64,
        into: String,
    },
    /// Let the starch settle and wash it; the cake stays, the water goes to `into`.
    Settle {
        milk: String,
        water: String,
        water_kg: f64,
        hours: f64,
        washings: u8,
        into: String,
    },
    /// Dry the starch in warm air.
    DryStarch { cake: String, air_k: f64 },
    /// Lay pieces in salt, brine or vinegar: `into` holds the pieces and `<into>-liquor` what
    /// is drawn off. A salt or liquid mass of zero leaves it out.
    Cure {
        food: String,
        food_kg: f64,
        salt: String,
        salt_kg: f64,
        liquid: String,
        liquid_kg: f64,
        thickness_m: f64,
        temperature_k: f64,
        days: f64,
        into: String,
    },
    /// Examine a lot.
    Examine { lot: String, test: Test },
}

/// Seen of a lot of the bench.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvisionLook {
    pub look: String,
}

/// Seen in a test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvisionSign {
    pub test: Test,
    pub verdict: String,
}

/// Backend truth (redacted by `player_view` with `Warning::Electro`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProvisionEvaluation {
    /// Elements (and unresolved masses) that entered the bench from the room; negative when
    /// they left it.
    pub exchange: BTreeMap<String, f64>,
    pub heat_j: f64,
    pub mucin_removed: Option<f64>,
    pub collagen_lost: Option<f64>,
    pub mineral_dissolved: Option<f64>,
    pub grade: Option<gelatin::Grade>,
    pub outcome: Option<preserve::Outcome>,
    pub keeps_days: f64,
}

impl ProvisionEvaluation {
    pub fn atmosphere_exchange(&self) -> BTreeMap<String, f64> {
        self.exchange.clone()
    }
}

fn refused(e: ProvisionError) -> LabError {
    match e {
        ProvisionError::Refused(code) => LabError::Invalid(format!("provisions:{code}")),
        ProvisionError::Data(m) => LabError::Chemistry(m),
    }
}

pub(crate) fn data_fingerprint() -> String {
    let hash = provisions::data::SOURCE
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    format!("FERM3-data-fnv1a64:{hash:016x}")
}

/// Time a FERM3 operation needs, s. `None` for other operations (the dry-plate and ADV1c
/// operations keep their own).
pub fn operation_seconds(op: &Operation) -> Option<f64> {
    let Operation::Provision(step) = op else {
        return None;
    };
    step_seconds(step)
}

fn step_seconds(step: &ProvisionStep) -> Option<f64> {
    let s = settings().ok()?;
    let t = &s.timing;
    let checked = |x: f64| (x.is_finite() && x >= 0.0).then_some(x);
    match step {
        ProvisionStep::Wash { .. } | ProvisionStep::Delime { .. } => Some(t.wash_s),
        ProvisionStep::Lime { days, .. } | ProvisionStep::Demineralise { days, .. } => {
            checked(*days).map(|d| t.transfer_s + d * 86_400.0)
        }
        ProvisionStep::PrecipitatePhosphate { .. }
        | ProvisionStep::Clarify { .. }
        | ProvisionStep::Rasp { .. } => Some(t.filter_s),
        ProvisionStep::Boil { hours, .. } => checked(*hours).map(|h| t.transfer_s + h * 3600.0),
        ProvisionStep::Blend { .. } | ProvisionStep::PackPhotographic { .. } => Some(t.transfer_s),
        ProvisionStep::Evaporate { .. } => Some(t.transfer_s + s.evaporate.hours * 3600.0),
        ProvisionStep::DryGelatin { .. } => Some(s.dry.days * 86_400.0),
        ProvisionStep::Settle {
            hours, washings, ..
        } => {
            checked(*hours).map(|h| t.settle_overhead_s + h * 3600.0 * (1.0 + f64::from(*washings)))
        }
        ProvisionStep::DryStarch { .. } => Some(86_400.0),
        ProvisionStep::Cure { days, .. } => checked(*days).map(|d| t.transfer_s + d * 86_400.0),
        ProvisionStep::Examine { .. } => Some(t.test_s),
    }
}

/// The dry-plate bench with hide pieces, bones, lime, acids, tubers, roots, meat, salt and
/// vinegar, and the glue tester.
pub fn standard_bench() -> Result<Bench, LabError> {
    let s = settings().map_err(refused)?;
    let b = &s.bench;
    let tables = Tables::builtin().map_err(|e| LabError::Chemistry(e.to_string()))?;
    let mut bench = crate::dry_plate::standard_bench()?;
    for (id, kind, kg) in [
        (HIDE_STOCK, Stock::Hide, b.hide_kg),
        (BONE_STOCK, Stock::Bone, b.bone_kg),
        (LIME_STOCK, Stock::Lime, b.lime_kg),
        (ACID_STOCK, Stock::HydrochloricAcid, b.acid_kg),
        (PHOSPHORIC_STOCK, Stock::PhosphoricAcid, b.phosphoric_kg),
        (WATER_STOCK, Stock::Water, b.water_kg),
        (MEAT_STOCK, Stock::Meat, b.meat_kg),
        (COMMON_SALT_STOCK, Stock::CommonSalt, b.salt_kg),
        (PURE_SALT_STOCK, Stock::PureSalt, b.salt_kg),
        (VINEGAR_STOCK, Stock::Vinegar, b.vinegar_kg),
    ] {
        bench
            .lots
            .insert(id.into(), provisions::stock(kind, kg).map_err(refused)?);
    }
    let crop = |e: chemifacta_core::fermentation::FermError| LabError::Chemistry(e.to_string());
    bench.lots.insert(
        TUBER_STOCK.into(),
        ferm::tuber_works_lot(b.tuber_kg, "ferm3:stock", &tables).map_err(crop)?,
    );
    bench.lots.insert(
        ROOT_STOCK.into(),
        ferm::root_works_lot(b.root_kg, "ferm3:stock", &tables).map_err(crop)?,
    );
    let i = &s.instruments;
    let fraction = (i.fraction_resolution, i.fraction_random);
    for (id, (resolution, random)) in [
        (
            JELLY_TESTER,
            (i.jelly_resolution_g * 1e-3, i.jelly_random_g * 1e-3),
        ),
        (ASH_ASSAY, fraction),
        (MOISTURE_BALANCE, fraction),
        (SALT_ASSAY, fraction),
        (ACID_ASSAY, fraction),
        (HYGROMETER, (i.activity_resolution, i.activity_random)),
    ] {
        bench.instruments.insert(
            id.into(),
            Instrument {
                kind: InstrumentKind::ProcessMeter,
                resolution,
                random_half_width: random,
                systematic_bias: 0.0,
                calibration: Calibration::Calibrated,
                uncalibrated_bias: 0.0,
            },
        );
    }
    Ok(bench)
}

/// The FERM3 laboratory.
pub fn provisions_lab(seed: u64) -> Result<Lab, LabError> {
    Lab::new_provisions(standard_bench()?, seed)
}

/// The look of a lot of FERM3's materials, for `ObserveElectro`; `None` for the photographic
/// and electrical lots the bench also carries.
pub(crate) fn view_lot(lot: &Lot) -> Result<Option<ProvisionLook>, LabError> {
    use provisions::*;
    let ours = [
        HIDE_MATERIAL,
        BONE_MATERIAL,
        OSSEIN_MATERIAL,
        LIQUOR_MATERIAL,
        JELLY_MATERIAL,
        GELATIN_MATERIAL,
        PHOSPHATE_MATERIAL,
        WASTE_MATERIAL,
        LIME_MATERIAL,
        ACID_MATERIAL,
        PHOSPHORIC_MATERIAL,
        STARCH_MILK_MATERIAL,
        STARCH_CAKE_MATERIAL,
        STARCH_PULP_MATERIAL,
        MEAT_MATERIAL,
        SALT_MATERIAL,
        VINEGAR_MATERIAL,
        PRESERVED_MEAT_MATERIAL,
        PRESERVED_ROOTS_MATERIAL,
        SPOILED_MATERIAL,
        BRINE_MATERIAL,
        ferm::TUBER_ITEM,
        ferm::ROOT_ITEM,
        ferm::DRIED_STARCH_ITEM,
    ];
    if !ours.contains(&lot.material.as_str()) && lot.origin != "ferm3:stock" {
        return Ok(None);
    }
    Ok(Some(ProvisionLook {
        look: view::appearance(lot).map_err(refused)?.into(),
    }))
}

/// Elements and unresolved masses of a lot, keyed as the bench's totals.
fn contents(lot: &Lot, e: &ElementTable) -> Result<BTreeMap<String, f64>, LabError> {
    let mut all = lot.element_mol(e).map_err(core)?;
    for (record, kg) in lot.unresolved_kg() {
        *all.entry(format!("unresolved:{record}")).or_default() += kg;
    }
    Ok(all)
}

fn lot_of(b: &Bench, id: &str) -> Result<Lot, LabError> {
    b.lots
        .get(id)
        .cloned()
        .ok_or_else(|| LabError::MissingVessel(id.into()))
}

impl Lab {
    /// FERM3: the provisions bench.
    pub fn new_provisions(bench: Bench, seed: u64) -> Result<Self, LabError> {
        let mut lab = Self::new_dry_plate(bench, seed)?;
        lab.provisions_mode = true;
        lab.manifest.model_version = "chemifacta-lab/0.1.0/model-23-provisions".into();
        lab.manifest.models.push(MODEL_TAG.into());
        lab.manifest.models.push(data_fingerprint());
        Ok(lab)
    }

    fn pv_portion(&self, b: &mut Bench, id: &str, kg: f64) -> Result<Lot, LabError> {
        take_lot_portions(self, b, &[(id, kg)])?
            .pop()
            .ok_or_else(|| LabError::MissingVessel(id.into()))
    }

    /// A portion, or none for zero mass.
    fn pv_maybe(&self, b: &mut Bench, id: &str, kg: f64) -> Result<Option<Lot>, LabError> {
        if kg == 0.0 {
            Ok(None)
        } else {
            self.pv_portion(b, id, kg).map(Some)
        }
    }

    /// Put a lot down and note how it looks.
    fn pv_set_down(
        &self,
        b: &mut Bench,
        id: &str,
        lot: Lot,
        r: &mut StepResult,
    ) -> Result<(), LabError> {
        if lot.mass_kg(&self.chemistry.elements).map_err(core)? <= 0.0 {
            b.lots.remove(id);
            return Ok(());
        }
        let look = view::appearance(&lot).map_err(refused)?;
        b.lots.insert(id.into(), lot);
        r.observations.push(Observation {
            vessel: id.into(),
            kind: ObservationKind::Electro(ElectroObservation::ProvisionLot(ProvisionLook {
                look: look.into(),
            })),
        });
        Ok(())
    }

    /// Note what left the room (or, with `into_bench`, came from it).
    fn pv_leave(
        &self,
        eval: &mut ProvisionEvaluation,
        gone: &Lot,
        into_bench: bool,
    ) -> Result<(), LabError> {
        let sign = if into_bench { 1.0 } else { -1.0 };
        for (k, v) in contents(gone, &self.chemistry.elements)? {
            *eval.exchange.entry(k).or_default() += sign * v;
        }
        Ok(())
    }

    fn pv_weigh(
        &self,
        b: &Bench,
        id: &str,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if let Some(lot) = b.lots.get(id) {
            let kg = lot.mass_kg(&self.chemistry.elements).map_err(core)?;
            reading(b, kg, Unit::Kilogram, id, BALANCE, r, rng)?;
        }
        Ok(())
    }

    pub(crate) fn provision_op(
        &self,
        b: &mut Bench,
        step: &ProvisionStep,
        r: &mut StepResult,
        rng: &mut u64,
    ) -> Result<(), LabError> {
        if !self.provisions_mode {
            return Err(LabError::Invalid(
                "use Lab::new_provisions for the provisions bench".into(),
            ));
        }
        let seconds = step_seconds(step)
            .ok_or_else(|| LabError::Invalid("provisions:days_out_of_range".into()))?;
        let mut eval = ProvisionEvaluation::default();
        // Lots to weigh once the step is over.
        let mut weighed: Vec<String> = Vec::new();
        match step {
            ProvisionStep::Wash {
                stock,
                water,
                water_kg,
                into,
            } => {
                check_cell_or_lot_empty(b, into)?;
                let water = self.pv_portion(b, water, *water_kg)?;
                let out = gelatin::wash(&lot_of(b, stock)?, &water).map_err(refused)?;
                self.pv_set_down(b, stock, out.kept, r)?;
                self.pv_set_down(b, into, out.drawn, r)?;
                weighed.push(stock.clone());
            }
            ProvisionStep::Lime {
                stock,
                lime,
                lime_kg,
                water,
                water_kg,
                temperature_k,
                days,
                into,
            } => {
                check_cell_or_lot_empty(b, into)?;
                let lime = self.pv_portion(b, lime, *lime_kg)?;
                let water = self.pv_portion(b, water, *water_kg)?;
                let out = gelatin::lime(&lot_of(b, stock)?, &lime, &water, *temperature_k, *days)
                    .map_err(refused)?;
                eval.mucin_removed = Some(out.mucin_removed);
                eval.collagen_lost = Some(out.collagen_lost);
                self.pv_set_down(b, stock, out.split.kept, r)?;
                self.pv_set_down(b, into, out.split.drawn, r)?;
                weighed.push(stock.clone());
            }
            ProvisionStep::Delime {
                stock,
                acid,
                acid_kg,
                water,
                water_kg,
                into,
            } => {
                check_cell_or_lot_empty(b, into)?;
                let acid = self.pv_portion(b, acid, *acid_kg)?;
                let water = self.pv_portion(b, water, *water_kg)?;
                let out = gelatin::delime(&lot_of(b, stock)?, &acid, &water).map_err(refused)?;
                self.pv_set_down(b, stock, out.kept, r)?;
                self.pv_set_down(b, into, out.drawn, r)?;
                weighed.push(stock.clone());
            }
            ProvisionStep::Demineralise {
                bone,
                acid,
                acid_kg,
                water,
                water_kg,
                temperature_k,
                days,
                into,
            } => {
                check_cell_or_lot_empty(b, into)?;
                let acid = self.pv_portion(b, acid, *acid_kg)?;
                let water = self.pv_portion(b, water, *water_kg)?;
                let out =
                    gelatin::demineralise(&lot_of(b, bone)?, &acid, &water, *temperature_k, *days)
                        .map_err(refused)?;
                eval.mineral_dissolved = Some(out.dissolved);
                self.pv_leave(&mut eval, &out.gas, false)?;
                self.pv_set_down(b, bone, out.ossein, r)?;
                self.pv_set_down(b, into, out.leach, r)?;
                weighed.push(bone.clone());
            }
            ProvisionStep::PrecipitatePhosphate {
                leach,
                lime,
                lime_kg,
                into,
            } => {
                check_cell_or_lot_empty(b, into)?;
                let lime = self.pv_portion(b, lime, *lime_kg)?;
                let out =
                    gelatin::precipitate_phosphate(&lot_of(b, leach)?, &lime).map_err(refused)?;
                self.pv_set_down(b, leach, out.drawn, r)?;
                self.pv_set_down(b, into, out.kept, r)?;
                weighed.push(into.clone());
            }
            ProvisionStep::Boil {
                stock,
                water,
                water_kg,
                temperature_k,
                hours,
                into,
            } => {
                check_cell_or_lot_empty(b, into)?;
                let water = self.pv_portion(b, water, *water_kg)?;
                let out = gelatin::boil(&lot_of(b, stock)?, &water, *temperature_k, *hours)
                    .map_err(refused)?;
                eval.heat_j = out.heat_j;
                self.pv_set_down(b, stock, out.kept, r)?;
                self.pv_set_down(b, into, out.drawn, r)?;
                weighed.push(into.clone());
            }
            ProvisionStep::Blend { first, second } => {
                if first == second {
                    return Err(LabError::Invalid("provisions:same_lot".into()));
                }
                let out =
                    gelatin::blend(&lot_of(b, first)?, &lot_of(b, second)?).map_err(refused)?;
                b.lots.remove(second);
                self.pv_set_down(b, first, out, r)?;
                weighed.push(first.clone());
            }
            ProvisionStep::Clarify {
                liquor,
                acid,
                acid_kg,
                into,
            } => {
                check_cell_or_lot_empty(b, into)?;
                let acid = self.pv_maybe(b, acid, *acid_kg)?;
                let out = gelatin::clarify(&lot_of(b, liquor)?, acid.as_ref()).map_err(refused)?;
                self.pv_set_down(b, liquor, out.kept, r)?;
                self.pv_set_down(b, into, out.drawn, r)?;
                weighed.push(liquor.clone());
            }
            ProvisionStep::Evaporate {
                liquor,
                solids_fraction,
                temperature_k,
            } => {
                let out = gelatin::evaporate(&lot_of(b, liquor)?, *solids_fraction, *temperature_k)
                    .map_err(refused)?;
                eval.heat_j = out.heat_j;
                self.pv_leave(&mut eval, &out.drawn, false)?;
                self.pv_set_down(b, liquor, out.kept, r)?;
                weighed.push(liquor.clone());
            }
            ProvisionStep::DryGelatin { jelly, air_k } => {
                let out = gelatin::dry(&lot_of(b, jelly)?, *air_k).map_err(refused)?;
                eval.heat_j = out.heat_j;
                let quality = gelatin::quality(&out.kept).map_err(refused)?;
                eval.grade = Some(gelatin::grade(&quality).map_err(refused)?);
                self.pv_leave(&mut eval, &out.drawn, false)?;
                self.pv_set_down(b, jelly, out.kept, r)?;
                weighed.push(jelly.clone());
            }
            ProvisionStep::PackPhotographic { sheets, into } => {
                check_cell_or_lot_empty(b, into)?;
                let lot = lot_of(b, sheets)?;
                if lot.material != provisions::GELATIN_MATERIAL {
                    return Err(LabError::Invalid("provisions:wrong_material".into()));
                }
                let quality = gelatin::quality(&lot).map_err(refused)?;
                let grade = gelatin::grade(&quality).map_err(refused)?;
                if grade != gelatin::Grade::Photographic {
                    return Err(LabError::Invalid("provisions:below_plate_standard".into()));
                }
                eval.grade = Some(grade);
                // [simplification] The plate bench counts its gelatin by weight alone, as the
                // merchant's: its elements leave the account here and its weight enters it.
                let packed = Lot::new(
                    PHOTO_GELATIN,
                    "",
                    vec![Component::Unresolved {
                        record: PHOTO_GELATIN.into(),
                        mass_kg: lot.mass_kg(&self.chemistry.elements).map_err(core)?,
                    }],
                );
                self.pv_leave(&mut eval, &lot, false)?;
                self.pv_leave(&mut eval, &packed, true)?;
                b.lots.remove(sheets);
                b.lots.insert(into.clone(), packed);
                weighed.push(into.clone());
            }
            ProvisionStep::Rasp {
                tuber,
                tuber_kg,
                water,
                water_kg,
                fineness,
                into,
            } => {
                let (milk, pulp) = (format!("{into}-milk"), format!("{into}-pulp"));
                check_cell_or_lot_empty(b, &milk)?;
                check_cell_or_lot_empty(b, &pulp)?;
                let tuber = self.pv_portion(b, tuber, *tuber_kg)?;
                let water = self.pv_portion(b, water, *water_kg)?;
                let out = starch::rasp(&tuber, &water, *fineness).map_err(refused)?;
                self.pv_set_down(b, &milk, out.kept, r)?;
                self.pv_set_down(b, &pulp, out.drawn, r)?;
                weighed.push(pulp);
            }
            ProvisionStep::Settle {
                milk,
                water,
                water_kg,
                hours,
                washings,
                into,
            } => {
                check_cell_or_lot_empty(b, into)?;
                let water = self.pv_maybe(b, water, *water_kg)?;
                let out = starch::settle(&lot_of(b, milk)?, water.as_ref(), *hours, *washings)
                    .map_err(refused)?;
                self.pv_set_down(b, milk, out.kept, r)?;
                self.pv_set_down(b, into, out.drawn, r)?;
                weighed.push(milk.clone());
            }
            ProvisionStep::DryStarch { cake, air_k } => {
                let out = starch::dry(&lot_of(b, cake)?, *air_k).map_err(refused)?;
                eval.heat_j = out.heat_j;
                self.pv_leave(&mut eval, &out.drawn, false)?;
                self.pv_set_down(b, cake, out.kept, r)?;
                weighed.push(cake.clone());
            }
            ProvisionStep::Cure {
                food,
                food_kg,
                salt,
                salt_kg,
                liquid,
                liquid_kg,
                thickness_m,
                temperature_k,
                days,
                into,
            } => {
                let drained = format!("{into}-liquor");
                check_cell_or_lot_empty(b, into)?;
                check_cell_or_lot_empty(b, &drained)?;
                let food = self.pv_portion(b, food, *food_kg)?;
                let salt = self.pv_maybe(b, salt, *salt_kg)?;
                let liquid = self.pv_maybe(b, liquid, *liquid_kg)?;
                let out = preserve::cure(
                    &food,
                    salt.as_ref(),
                    liquid.as_ref(),
                    *thickness_m,
                    *temperature_k,
                    *days,
                )
                .map_err(refused)?;
                eval.outcome = Some(out.outcome);
                eval.keeps_days = out.keeps_days;
                self.pv_set_down(b, into, out.food, r)?;
                self.pv_set_down(b, &drained, out.liquor, r)?;
                weighed.push(into.clone());
            }
            ProvisionStep::Examine { lot: id, test } => {
                let lot = lot_of(b, id)?;
                let seen = view::examine(&lot, *test).map_err(refused)?;
                self.advance(b, seconds)?;
                if let Some(value) = seen.value {
                    let (unit, instrument, value) = match test {
                        Test::Jelly => (Unit::Kilogram, JELLY_TESTER, value * 1e-3),
                        Test::WaterActivity => (Unit::Fraction, HYGROMETER, value),
                        Test::Ash => (Unit::Fraction, ASH_ASSAY, value),
                        Test::Moisture => (Unit::Fraction, MOISTURE_BALANCE, value),
                        Test::Salt => (Unit::Fraction, SALT_ASSAY, value),
                        _ => (Unit::Fraction, ACID_ASSAY, value),
                    };
                    reading(b, value, unit, id, instrument, r, rng)?;
                }
                if !seen.verdict.is_empty() {
                    r.observations.push(Observation {
                        vessel: id.clone(),
                        kind: ObservationKind::Electro(ElectroObservation::ProvisionSign(
                            ProvisionSign {
                                test: *test,
                                verdict: seen.verdict.into(),
                            },
                        )),
                    });
                }
                if *test == Test::Look {
                    r.observations.push(Observation {
                        vessel: id.clone(),
                        kind: ObservationKind::Electro(ElectroObservation::ProvisionLot(
                            ProvisionLook {
                                look: view::appearance(&lot).map_err(refused)?.into(),
                            },
                        )),
                    });
                }
            }
        }
        if !matches!(step, ProvisionStep::Examine { .. }) {
            self.advance(b, seconds)?;
        }
        for id in weighed {
            self.pv_weigh(b, &id, r, rng)?;
        }
        r.warnings
            .push(Warning::Electro(Box::new(ElectroEvaluation::Provision(
                Box::new(eval),
            ))));
        Ok(())
    }
}
