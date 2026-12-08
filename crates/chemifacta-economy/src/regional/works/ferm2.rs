//! FERM2-3 (docs/core/FERM2-3.md): the pharmaceutical works (製薬所), the
//! solvent works (溶剤所) and the sugar refinery (精糖所).
//!
//! - The pharmaceutical works takes the warehouse's phenol (salicylic acid),
//!   salicylic acid (acetylsalicylic acid) or acetic acid (acetanilide), buys
//!   the rest from the merchants and sends the product to the warehouse.
//! - The solvent works makes ether or chloroform of the warehouse's spirit.
//! - The sugar refinery takes the sugar syrup the pre-treatment works press
//!   from the sugar root, and keeps its bone-black in the warehouse: the
//!   revivified black goes back, the merchants' fresh black makes up what wore.
//!
//! The batches are the chemistry of `chemifacta_core::pharma::works` and
//! `food::works`; a day's merchants' chemicals are what their lots add (checked
//! against the elements as at the fermentation works). The works share
//! `FermState` and `FermRecord` with those of FERM1-2.
//!
//! FERM3 adds the glue works (hide pieces or bones; lime, acid and river
//! water; glue and gelatin) and the preserving works (meat or roots; salt, or
//! the warehouse's acetic acid let down to a pickling vinegar). Their days are
//! those of `chemifacta_core::provisions::works`.

use super::ferm::{FermLimit, FermWorksSettings, to_region};
use super::resin::Medium;
use super::*;
use chemifacta_core::{
    food::{self, works as food_works},
    pharma::{
        self,
        works::{self as pharma_works, PharmaMake, Practice, SolventMake},
    },
    provisions::{
        self, ProvisionError, Stock,
        works::{
            self as provision_works, GlueRaw, GlueSetting, GlueTarget, PreserveFood,
            PreserveMethod, PreserveSetting,
        },
    },
    works_bridge::{Batch, Output, Waste},
};

/// Heat below which no coal is drawn, J.
const HEAT_TRACE_J: f64 = 1e-3;

/// The chemistry tables of the pharmaceutical works, read once.
fn pharma_tables() -> Result<&'static pharma::Tables> {
    static T: OnceLock<std::result::Result<pharma::Tables, String>> = OnceLock::new();
    T.get_or_init(|| pharma::Tables::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

/// The chemistry tables of the sugar refinery, read once.
fn food_tables() -> Result<&'static food::Tables> {
    static T: OnceLock<std::result::Result<food::Tables, String>> = OnceLock::new();
    T.get_or_init(|| food::Tables::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

/// Ratio of what unspecified (off-standard) sugar fetches to what granulated
/// sugar fetches: raw sugar 12.5 against refined 17.5 silver a kg (FERM1.md 2.3).
pub const OFF_SPEC_SUGAR_RATIO: f64 = 12.5 / 17.5;
#[allow(unused_imports)]
pub use crate::ceramics_market::SUGAR_PRICE_RATIO;

/// The main feed of a FERM2 kind's setting: the warehouse item, and what is
/// short without it.
fn main_feed(state: &FermState) -> Result<(&'static str, FermLimit)> {
    if let Some(make) = state.pharma {
        return Ok(match make {
            PharmaMake::SalicylicKolbe | PharmaMake::SalicylicSchmitt => {
                (PHENOL, FermLimit::Phenol)
            }
            PharmaMake::Aspirin => (SALICYLIC_ACID, FermLimit::SalicylicAcid),
            PharmaMake::Acetanilide => (ACETIC_ACID, FermLimit::AceticAcid),
        });
    }
    if state.solvent.is_some() {
        return Ok((ETHANOL, FermLimit::Spirit));
    }
    if state.refinery {
        return Ok((SUGAR_SYRUP, FermLimit::SugarSyrup));
    }
    if let Some(glue) = state.glue {
        return Ok(match glue.raw {
            GlueRaw::Hide => (HIDE_PIECES, FermLimit::HidePieces),
            GlueRaw::Bone => (ANIMAL_BONE, FermLimit::AnimalBone),
        });
    }
    if let Some(preserving) = state.preserving {
        return Ok(match preserving.food {
            PreserveFood::Meat => (ANIMAL_MEAT, FermLimit::AnimalMeat),
            PreserveFood::Tuber => (CROP_TUBER, FermLimit::Tuber),
            PreserveFood::SweetRoot => (CROP_ROOT, FermLimit::SugarRoot),
        });
    }
    Err(error("a FERM2 works without its setting"))
}

/// The item a make puts in the warehouse.
fn product_item(state: &FermState) -> Result<&'static str> {
    if let Some(make) = state.pharma {
        return Ok(match make {
            PharmaMake::SalicylicKolbe | PharmaMake::SalicylicSchmitt => SALICYLIC_ACID,
            PharmaMake::Aspirin => ASPIRIN,
            PharmaMake::Acetanilide => ACETANILIDE,
        });
    }
    if let Some(make) = state.solvent {
        return Ok(match make {
            SolventMake::Ether => ETHER,
            SolventMake::Chloroform => CHLOROFORM,
        });
    }
    if state.refinery {
        return Ok(GRANULATED_SUGAR);
    }
    Err(error("a FERM2 works without its setting"))
}

/// Whether the setting pickles (and so takes the warehouse's acetic acid).
fn pickles(state: &FermState) -> bool {
    state
        .preserving
        .is_some_and(|s| s.method == PreserveMethod::Vinegar)
}

/// A day's chemistry: the batch and its product's item, the refinery's
/// bone-black, a second product, and the glue works' phosphate (FIX7).
struct Made {
    batch: Batch,
    item: &'static str,
    char_back: Option<Lot>,
    second: Option<(&'static str, Lot)>,
    phosphate: Option<Lot>,
}

/// The way a works of this practice runs its pharmaceutical or solvent vats.
fn practice_of(state: &FermState) -> Practice {
    if state.practice == 0 {
        Practice::Ferm2
    } else {
        Practice::Fix7
    }
}

/// `Ok(Err(()))`: the model refuses the day.
fn provided<T>(res: std::result::Result<T, ProvisionError>) -> Result<std::result::Result<T, ()>> {
    match res {
        Ok(v) => Ok(Ok(v)),
        Err(ProvisionError::Refused(_)) => Ok(Err(())),
        Err(e) => Err(error(e)),
    }
}

/// A day's wastes by port: a port releases once a day, so its lots are one.
#[derive(Default)]
struct Drains(BTreeMap<&'static str, (Option<Waste>, Vec<Lot>)>);

impl Drains {
    fn add(&mut self, port: &'static str, to: Waste, lot: Lot) {
        if !lot.components.is_empty() {
            let drain = self.0.entry(port).or_default();
            drain.0 = Some(to);
            drain.1.push(lot);
        }
    }

    fn outputs(self) -> std::result::Result<Vec<Output>, ProvisionError> {
        let mut outputs = Vec::new();
        for (port, (to, lots)) in self.0 {
            let Some(to) = to else {
                continue;
            };
            let material = match to {
                Waste::Air => provisions::VAPOUR_MATERIAL,
                _ => provisions::WASTE_MATERIAL,
            };
            outputs.push(Output {
                port: port.to_owned(),
                to,
                lot: provision_works::pooled(&lots, material, "ferm3:works")?,
            });
        }
        Ok(outputs)
    }
}

/// `keep_phosphate` (FIX7): the precipitated phosphate goes to the warehouse
/// instead of the dump.
fn glue_day(
    setting: GlueSetting,
    feed: &Lot,
    keep_phosphate: bool,
) -> std::result::Result<Option<Made>, ProvisionError> {
    let kg = provisions::mass_kg(feed)?;
    let need = provision_works::glue_need(kg, setting.raw)?;
    let lime_kg = need.lime_kg;
    let acid_kg = need.hcl_kg / provisions::settings()?.bench.acid_strength;
    let lime = provisions::stock(Stock::Lime, lime_kg)?;
    let acid = provisions::stock(Stock::HydrochloricAcid, acid_kg)?;
    let water = provisions::stock(Stock::Water, need.water_kg)?;
    let day = provision_works::run_glue(feed, setting, &lime, &acid, &water)?;
    let mut products = Vec::new();
    let mut drains = Drains::default();
    for p in day.products {
        let edible = setting.target == GlueTarget::Gelatin
            && matches!(
                p.grade,
                provisions::gelatin::Grade::Photographic | provisions::gelatin::Grade::Edible
            );
        match p.grade {
            provisions::gelatin::Grade::Unsaleable => {
                drains.add("glue-spoiled", Waste::Land, p.lot);
            }
            _ if edible => products.push((EDIBLE_GELATIN, p.lot)),
            _ => products.push((ANIMAL_GLUE, p.lot)),
        }
    }
    let mut phosphate = None;
    match day.phosphate {
        Some(lot) if keep_phosphate => phosphate = Some(lot),
        Some(lot) => drains.add("glue-phosphate", Waste::Land, lot),
        None => {}
    }
    for lot in day.wastes {
        let (port, to) = if lot.material == provisions::HIDE_MATERIAL
            || lot.material == provisions::OSSEIN_MATERIAL
        {
            ("glue-spent-stock", Waste::Land)
        } else if lot.origin == "ferm3:filter_cake" {
            ("glue-filter-cake", Waste::Land)
        } else {
            ("glue-liquor", Waste::River)
        };
        drains.add(port, to, lot);
    }
    for lot in day.vapour {
        drains.add("glue-vapour", Waste::Air, lot);
    }
    let mut products = products.into_iter();
    let Some((item, product)) = products.next() else {
        return Ok(None);
    };
    Ok(Some(Made {
        batch: Batch {
            product,
            wastes: drains.outputs()?,
            merchants: vec![("lime", lime_kg), ("hydrochloric_acid", acid_kg)],
            kept_water_kg: need.water_kg,
            cooling_water_kg: 0.0,
            heat_j: day.heat_j,
        },
        item,
        char_back: None,
        second: products.next(),
        phosphate,
    }))
}

fn preserving_day(
    setting: PreserveSetting,
    feed: &Lot,
    acid: Option<&Lot>,
) -> std::result::Result<Option<Made>, ProvisionError> {
    let kg = provisions::mass_kg(feed)?;
    let need = provision_works::preserve_need(kg, setting)?;
    let salt = (need.salt_kg > 0.0)
        .then(|| provisions::stock(Stock::CommonSalt, need.salt_kg))
        .transpose()?;
    // The river's water makes up what the warehouse's acid does not bring.
    let brought = match acid {
        Some(a) => provision_works::water_kg(a)?,
        None => 0.0,
    };
    let water_kg = (need.water_kg - brought).max(0.0) * (1.0 + 1e-6);
    let water = (water_kg > 0.0)
        .then(|| provisions::stock(Stock::Water, water_kg))
        .transpose()?;
    let liquor = match (setting.method, acid, &water) {
        (PreserveMethod::Salt, _, water) => water.clone(),
        (PreserveMethod::Vinegar, Some(acid), Some(water)) => {
            Some(provision_works::pickling_liquor(acid, water)?)
        }
        _ => return Ok(None),
    };
    let day = provision_works::run_preserving(feed, setting, salt.as_ref(), liquor.as_ref())?;
    if !matches!(
        day.outcome,
        provisions::preserve::Outcome::KeepsLong | provisions::preserve::Outcome::KeepsShort
    ) {
        return Ok(None);
    }
    let mut drains = Drains::default();
    for lot in day.liquors {
        drains.add("curing-liquor", Waste::River, lot);
    }
    let merchants = if need.salt_kg > 0.0 {
        vec![("salt", need.salt_kg)]
    } else {
        Vec::new()
    };
    Ok(Some(Made {
        batch: Batch {
            product: provision_works::stored_food(&day.product),
            wastes: drains.outputs()?,
            merchants,
            kept_water_kg: water_kg,
            cooling_water_kg: 0.0,
            heat_j: 0.0,
        },
        item: PRESERVED_FOOD,
        char_back: None,
        second: None,
        phosphate: None,
    }))
}

fn medium_of(to: Waste) -> Medium {
    match to {
        Waste::River => Medium::River,
        Waste::Air => Medium::Air,
        Waste::Land => Medium::Land,
    }
}

/// What a day of the batch asks of the works.
struct Need2 {
    feeds: Vec<(&'static str, ItemPlan)>,
    heat_j: f64,
    water_kg: f64,
    merchants: Vec<(&'static str, f64)>,
}

/// Why a day of some size cannot run.
#[derive(Clone, Copy)]
enum Short {
    /// Something the works needs is short.
    Of(FermLimit),
    /// The model refuses the lot, which includes a charge too small for its
    /// operations. It names the main feed, but says nothing about a shortage.
    Refused(FermLimit),
}

impl Short {
    fn limit(self) -> FermLimit {
        match self {
            Self::Of(limit) | Self::Refused(limit) => limit,
        }
    }
}

struct Plan2 {
    grams: u64,
    feeds: Vec<(&'static str, ItemPlan)>,
    coal_kg: f64,
    reagent_silver: u64,
    freight: f64,
}

/// Silver of a day's merchants' chemicals (the same codes at the same price).
/// `acid_content` is the HCl in a kg of the hydrochloric acid the works buys
/// (1 for the pharmaceutical works, which counts the HCl itself).
fn merchants_silver(
    prices: &WorksInputPrices,
    merchants: &[(&'static str, f64)],
    acid_content: f64,
) -> Result<u64> {
    let mut silver = 0u64;
    for (code, kg) in merchants {
        let share = if *code == "hydrochloric_acid" {
            prices.content_share(acid_content)
        } else {
            1.0
        };
        silver = silver
            .checked_add(charge_value(kg * share * prices.ferm2_price(code)?)?)
            .ok_or_else(|| error("merchant silver overflow"))?;
    }
    Ok(silver)
}

/// Run the day's chemistry on lots of the warehouse (`second`: the refinery's
/// bone-black or the pickling acid). `Ok(Err(()))`: the feed is one the model
/// refuses (the day falls short).
fn run_batch(
    state: &FermState,
    feed: &Lot,
    second: Option<&Lot>,
) -> Result<std::result::Result<Made, ()>> {
    if let Some(setting) = state.glue {
        let keep = state.practice > 0;
        return Ok(provided(glue_day(setting, feed, keep))?.and_then(|m| m.ok_or(())));
    }
    if let Some(setting) = state.preserving {
        return Ok(provided(preserving_day(setting, feed, second))?.and_then(|m| m.ok_or(())));
    }
    let plain = |batch: Batch| -> Result<Made> {
        Ok(Made {
            batch,
            item: product_item(state)?,
            char_back: None,
            second: None,
            phosphate: None,
        })
    };
    if let Some(make) = state.pharma {
        let practice = practice_of(state);
        return match pharma_works::run_pharma_as(make, feed, practice, pharma_tables()?) {
            Ok(b) => Ok(Ok(plain(b)?)),
            Err(pharma::PharmaError::Refused(_)) => Ok(Err(())),
            Err(e) => Err(error(e)),
        };
    }
    if let Some(make) = state.solvent {
        let practice = practice_of(state);
        return match pharma_works::run_solvent_as(make, feed, practice, pharma_tables()?) {
            Ok(b) => Ok(Ok(plain(b)?)),
            Err(pharma::PharmaError::Refused(_)) => Ok(Err(())),
            Err(e) => Err(error(e)),
        };
    }
    match food_works::run_refinery(feed, second, food_tables()?) {
        Ok(r) => Ok(Ok(Made {
            char_back: Some(r.char_back),
            ..plain(r.batch)?
        })),
        Err(food::FoodError::Refused(_)) => Ok(Err(())),
        Err(e) => Err(error(e)),
    }
}

/// The largest day of up to `full` grams that runs and what holds it back, or,
/// if no day runs, what is short.
fn largest_day(
    full: u64,
    mut try_day: impl FnMut(u64) -> Result<std::result::Result<Plan2, Short>>,
) -> Result<std::result::Result<(Plan2, Option<FermLimit>), FermLimit>> {
    let mut short = match try_day(full)? {
        Ok(plan) => return Ok(Ok((plan, None))),
        Err(short) => short,
    };
    // The shortage of the smallest day tried.
    let mut lacking = match short {
        Short::Of(limit) => Some(limit),
        Short::Refused(_) => None,
    };
    let (mut low, mut high) = (0, full);
    let mut best: Option<Plan2> = None;
    while high - low > (full / 1_000_000).max(1) {
        let mid = low + (high - low) / 2;
        match try_day(mid)? {
            Ok(plan) => {
                low = plan.grams;
                best = Some(plan);
            }
            Err(s) => {
                high = mid;
                short = s;
                if let Short::Of(limit) = s {
                    lacking = Some(limit);
                }
            }
        }
    }
    Ok(match best {
        // The failure just above the day that runs holds it back.
        Some(plan) => Ok((plan, Some(short.limit()))),
        // No day runs. The smallest ones are refused as too small a charge, so
        // a shortage says more than that last refusal.
        None => Err(lacking.unwrap_or(short.limit())),
    })
}

impl RegionalIndustry {
    pub(super) fn ferm2_works_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .ferm
            .ok_or_else(|| error("FERM2 works without its settings"))?;
        let (main, limit) = main_feed(&state)?;
        if self.works_item_kg(main)? <= 0.0 {
            return Ok(Err(limit.reason()));
        }
        if pickles(&state) && self.works_item_kg(ACETIC_ACID)? <= 0.0 {
            return Ok(Err(FermLimit::AceticAcid.reason()));
        }
        Ok(Ok(()))
    }

    /// What a day of `grams` of the main feed needs, or what falls short.
    fn ferm2_need(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
    ) -> Result<std::result::Result<Need2, Short>> {
        let settings = FermWorksSettings::bundled()?;
        let to = works.position;
        let kg = grams as f64 / 1000.0;
        let cooling = kg
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("FERM2 works settings"))?
                .water_kg_per_kg;
        let state = works
            .ferm
            .ok_or_else(|| error("FERM2 works without its settings"))?;
        let (main, limit) = main_feed(&state)?;
        let Some((plan, preview)) = self.preview_feed(main, kg, road, to_region(region), to)?
        else {
            return Ok(Err(Short::Of(limit)));
        };
        let mut feeds = vec![(main, plan)];
        let mut second_preview = None;
        if state.refinery {
            // The black on hand, up to what the day wears (the rest is bought).
            let s = food_works::sucrose_kg(&preview, food_tables()?).map_err(error)?;
            let want = 0.8 * s;
            let have = self.works_item_kg(BONE_CHAR)?;
            let take = want.min(have);
            if take > 1e-6
                && let Some((char_plan, lot)) =
                    self.preview_feed(BONE_CHAR, take, road, to_region(region), to)?
            {
                feeds.push((BONE_CHAR, char_plan));
                second_preview = Some(lot);
            }
        }
        if let Some(setting) = state.preserving
            && pickles(&state)
        {
            // Enough of the warehouse's acid for the pickling vinegar.
            let have = self.works_item_kg(ACETIC_ACID)?;
            let pure = self.acetic_pure_kg()?;
            let want = provisions::mass_kg(&preview)
                .and_then(|kg| provision_works::preserve_need(kg, setting))
                .map_err(error)?
                .acid_kg;
            if pure <= 0.0 {
                return Ok(Err(Short::Of(FermLimit::AceticAcid)));
            }
            let take = want * have / pure * (1.0 + 1e-6);
            let Some((acid_plan, lot)) =
                self.preview_feed(ACETIC_ACID, take, road, to_region(region), to)?
            else {
                return Ok(Err(Short::Of(FermLimit::AceticAcid)));
            };
            feeds.push((ACETIC_ACID, acid_plan));
            second_preview = Some(lot);
        }
        let Ok(Made { batch, .. }) = run_batch(&state, &preview, second_preview.as_ref())? else {
            return Ok(Err(Short::Refused(limit)));
        };
        Ok(Ok(Need2 {
            feeds,
            heat_j: batch.heat_j,
            water_kg: cooling + batch.cooling_water_kg + batch.kept_water_kg,
            merchants: batch.merchants,
        }))
    }

    fn ferm2_day(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<Plan2, Short>> {
        let pos = works.position;
        let need = match self.ferm2_need(works, grams, road, region)? {
            Ok(need) => need,
            Err(short) => return Ok(Err(short)),
        };
        let mut freight: f64 = need.feeds.iter().map(|(_, p)| p.freight).sum();
        // The glue works buys its hydrochloric acid as the trade's solution.
        let acid_content = if works.kind == WorksKind::GlueWorks {
            provisions::settings().map_err(error)?.bench.acid_strength
        } else {
            1.0
        };
        let reagent_silver =
            merchants_silver(&self.input_prices()?, &need.merchants, acid_content)?;
        let reagent_kg: f64 = need.merchants.iter().map(|(_, kg)| kg).sum();
        if reagent_kg > 0.0 {
            let city = road.city;
            let Some(rate) = road.per_kg(region, city, pos)? else {
                return Ok(Err(Short::Of(FermLimit::ReagentRoad)));
            };
            freight += reagent_kg * rate;
        }
        let mut coal_kg = 0.0;
        if need.heat_j > HEAT_TRACE_J {
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, pos)?
            else {
                return Ok(Err(Short::Of(FermLimit::Fuel)));
            };
            coal_kg = need.heat_j / combustion;
            if coal_kg > reach + 1e-6 {
                return Ok(Err(Short::Of(FermLimit::Fuel)));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, coal_kg, road, region, pos)?
                .freight();
        }
        if need.water_kg > 0.0 && need.water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(Short::Of(FermLimit::Water)));
        }
        if reagent_silver > available {
            return Ok(Err(Short::Of(FermLimit::ReagentFunds)));
        }
        if reagent_silver + charge_value(freight)? > available {
            return Ok(Err(Short::Of(FermLimit::Funds)));
        }
        Ok(Ok(Plan2 {
            grams,
            feeds: need.feeds,
            coal_kg,
            reagent_silver,
            freight,
        }))
    }

    /// One day of a FERM2 works.
    pub(super) fn step_ferm2_works(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let pos = works.position;
        let node = self.water_node_at_works(pos)?;
        let full = works.grams_per_day;
        let (plan, limit) = match largest_day(full, |grams| {
            self.ferm2_day(works, grams, at.road, at.region, node, at.available)
        })? {
            Ok(found) => found,
            Err(limit) => return Ok(Err(limit.reason())),
        };
        let state = works
            .ferm
            .ok_or_else(|| error("FERM2 works without its settings"))?;
        let mut lots: BTreeMap<&'static str, Lot> = BTreeMap::new();
        for (item, item_plan) in &plan.feeds {
            let lot = self
                .store_take_parts(item, &item_plan.parts)?
                .ok_or_else(|| error(format!("FERM2 works {item}")))?;
            lots.insert(item, lot);
        }
        let (main, _) = main_feed(&state)?;
        let acid = pickles(&state).then(|| lots.get(ACETIC_ACID)).flatten();
        let Ok(Made {
            batch,
            item: product_item,
            char_back,
            second,
            phosphate,
        }) = run_batch(&state, &lots[main], lots.get(BONE_CHAR).or(acid))?
        else {
            return Err(error("FERM2 works: the feed the plan took is refused"));
        };
        let settings = FermWorksSettings::bundled()?;
        let cooling = plan.grams as f64 / 1000.0
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("FERM2 works settings"))?
                .water_kg_per_kg;
        let feed_kg = lot_kg(&lots[main])?;
        let acid_kg = acid.map(lot_kg).transpose()?;

        // The balance of the day: what the warehouse gave and the water kept,
        // against the product, the wastes and the black; the difference is the
        // merchants'.
        let feed_refs: Vec<&Lot> = lots.values().collect();
        let mut outputs: Vec<&Lot> = vec![&batch.product];
        outputs.extend(batch.wastes.iter().map(|w| &w.lot));
        if let Some(c) = &char_back {
            outputs.push(c);
        }
        if let Some((_, lot)) = &second {
            outputs.push(lot);
        }
        if let Some(lot) = &phosphate {
            outputs.push(lot);
        }
        self.resin_external_inputs(
            &feed_refs,
            &outputs,
            &[],
            batch.kept_water_kg,
            "FERM2 works",
            None,
        )?;
        let mut released_kg: BTreeMap<String, f64> = BTreeMap::new();
        let Batch {
            product,
            wastes,
            merchants,
            kept_water_kg,
            cooling_water_kg,
            ..
        } = batch;
        for w in wastes {
            let kg =
                self.resin_waste(works, node, &w.port, medium_of(w.to), w.lot, day, emissions)?;
            *released_kg.entry(w.port).or_default() += kg;
        }
        let mut outputs_kg = BTreeMap::new();
        outputs_kg.insert(product_item.to_owned(), lot_kg(&product)?);
        self.store_add_at(product_item, product, Some(pos))?;
        if let Some((item, lot)) = second {
            *outputs_kg.entry(item.to_owned()).or_default() += lot_kg(&lot)?;
            self.store_add_at(item, lot, Some(pos))?;
        }
        if let Some(c) = char_back {
            self.store_add_at(BONE_CHAR, c, Some(pos))?;
        }
        if let Some(lot) = phosphate {
            outputs_kg.insert(PRECIPITATED_PHOSPHATE.to_owned(), lot_kg(&lot)?);
            self.store_add_at(PRECIPITATED_PHOSPHATE, lot, Some(pos))?;
        }

        // The heat the works asked for: coal.
        let mut coal_kg = 0.0;
        if plan.coal_kg > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("FERM2 works coal"))?;
            coal_kg = lot_kg(&coal)?;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        let parcel = self.draw_river(node, cooling + cooling_water_kg + kept_water_kg)?;
        let water_t = self.return_river(
            works,
            node,
            parcel,
            kept_water_kg,
            "ferm2-works-water",
            day,
            emissions,
        )?;
        let mut used_kg: BTreeMap<String, f64> = merchants
            .iter()
            .map(|(c, kg)| ((*c).to_owned(), *kg))
            .collect();
        if let Some(kg) = acid_kg {
            used_kg.insert(ACETIC_ACID.to_owned(), kg);
        }
        let record = FermRecord {
            feed_kg,
            used_kg,
            coal_kg,
            water_t,
            released_kg,
            reagent_silver: plan.reagent_silver,
            own_kg: BTreeMap::new(),
            strength: 0.0,
            beer_ethanol_fraction: 0.0,
            electric_kwh: 0.0,
            limit,
        };
        Ok(Ok((
            WorksRecord {
                input_kg: feed_kg,
                outputs_kg,
                ferm: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    // ----------------------------------------------- the buyers' inspection

    /// The inspection of a FERM2 product item before a sale: the warehouse's
    /// lot is tested by its true composition against the standard of its
    /// ware (a pharmacopoeia, or the granulated-sugar standard). A failing
    /// lot is refused by the apothecaries and the hospitals; a failing sugar is
    /// sold as raw sugar (see `sugar_price_ratio`).
    pub fn ferm2_stock_meets_spec(&self, item: &str) -> Result<bool> {
        let Some(lot) = self.works_store.get(item) else {
            return Ok(false);
        };
        use chemifacta_core::pharma::view::Product as P;
        let pharma_product = match item {
            SALICYLIC_ACID => Some(P::SalicylicAcid),
            ASPIRIN => Some(P::Aspirin),
            ACETANILIDE => Some(P::Acetanilide),
            ETHER => Some(P::Ether),
            CHLOROFORM => Some(P::Chloroform),
            _ => None,
        };
        if let Some(product) = pharma_product {
            return pharma_works::meets_spec(product, lot, pharma_tables()?).map_err(error);
        }
        if item == GRANULATED_SUGAR {
            return food_works::meets_spec(
                food::view::Product::GranulatedSugar,
                lot,
                food_tables()?,
            )
            .map_err(error);
        }
        Err(error("not a FERM2 product"))
    }

    /// The shipping inspection of a pharmacopoeial ware: refused unless it
    /// meets the standard.
    pub fn inspect_pharma_stock(&self, item: &str, empty: WorksRefusal) -> Result<()> {
        if self.works_item_kg(item)? <= 0.0 {
            return Err(refusal(empty));
        }
        if self.ferm2_stock_meets_spec(item)? {
            Ok(())
        } else {
            Err(refusal(WorksRefusal::OffSpecification))
        }
    }

    /// What the granulated sugar in the warehouse fetches against the standard
    /// price: 1 if it meets the standard, else the raw sugar's share.
    pub fn sugar_price_ratio(&self) -> Result<f64> {
        Ok(if self.ferm2_stock_meets_spec(GRANULATED_SUGAR)? {
            1.0
        } else {
            OFF_SPEC_SUGAR_RATIO
        })
    }

    /// FERM3: the shipping inspection of glue, edible gelatin, starch or
    /// preserved food: refused unless the warehouse's lot meets its standard.
    pub fn inspect_provision_stock(&self, item: &str, empty: WorksRefusal) -> Result<()> {
        let Some(lot) = self.works_store.get(item) else {
            return Err(refusal(empty));
        };
        if self.works_item_kg(item)? <= 0.0 {
            return Err(refusal(empty));
        }
        let meets = match item {
            ANIMAL_GLUE => provision_works::glue_meets_spec(lot),
            EDIBLE_GELATIN => provision_works::edible_meets_spec(lot),
            DRIED_STARCH => provision_works::starch_meets_spec(lot),
            PRESERVED_FOOD => provision_works::food_meets_spec(lot),
            _ => return Err(error("not a FERM3 product")),
        };
        if meets.map_err(error)? {
            Ok(())
        } else {
            Err(refusal(WorksRefusal::OffSpecification))
        }
    }

    /// FERM3: what the warehouse's glue or preserved food fetches against its
    /// reference price.
    pub fn provision_price_ratio(&self, item: &str) -> Result<f64> {
        let lot = self
            .works_store
            .get(item)
            .ok_or_else(|| error("no stock to price"))?;
        match item {
            ANIMAL_GLUE => provision_works::glue_price_ratio(lot),
            PRESERVED_FOOD => provision_works::food_price_ratio(lot),
            _ => return Err(error("this ware has one price")),
        }
        .map_err(error)
    }

    /// Kilograms of an item that is sold whole (the product's mass).
    pub fn ferm2_stock_kg(&self, item: &str) -> Result<f64> {
        self.works_item_kg(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(grams: u64) -> Plan2 {
        Plan2 {
            grams,
            feeds: Vec::new(),
            coal_kg: 0.0,
            reagent_silver: 0,
            freight: 0.0,
        }
    }

    /// FIX5: what `largest_day` reports for a works of 200 kg whose days of
    /// each size fail as `short` says (`None`: the day runs).
    fn reported(short: impl Fn(u64) -> Option<Short>) -> (u64, Option<FermLimit>) {
        let found = largest_day(200_000, |grams| {
            Ok(match short(grams) {
                None => Ok(plan(grams)),
                Some(s) => Err(s),
            })
        })
        .unwrap();
        match found {
            Ok((plan, limit)) => (plan.grams, limit),
            Err(limit) => (0, Some(limit)),
        }
    }

    const TOO_SMALL: Short = Short::Refused(FermLimit::HidePieces);

    #[test]
    fn fix5_a_charge_too_small_for_the_model_does_not_hide_the_shortage() {
        let no_coal = |g| {
            Some(if g < 25 {
                TOO_SMALL
            } else {
                Short::Of(FermLimit::Fuel)
            })
        };
        assert_eq!(reported(no_coal), (0, Some(FermLimit::Fuel)));
        // Less stock than a full day: coal is still what no day can do without.
        let little_stock = |g| {
            Some(if g < 25 {
                TOO_SMALL
            } else if g > 20_000 {
                Short::Of(FermLimit::HidePieces)
            } else {
                Short::Of(FermLimit::Fuel)
            })
        };
        assert_eq!(reported(little_stock), (0, Some(FermLimit::Fuel)));
    }

    #[test]
    fn fix5_a_lot_refused_at_every_size_names_the_main_feed() {
        let refused = |_| Some(TOO_SMALL);
        assert_eq!(reported(refused), (0, Some(FermLimit::HidePieces)));
    }

    #[test]
    fn fix5_a_smaller_day_is_held_back_by_the_failure_just_above_it() {
        let (grams, limit) = reported(|g| match g {
            0..25 => Some(TOO_SMALL),
            25..=50_000 => None,
            _ => Some(Short::Of(FermLimit::Water)),
        });
        assert!((49_999..=50_000).contains(&grams), "{grams}");
        assert_eq!(limit, Some(FermLimit::Water));
        assert_eq!(reported(|_| None), (200_000, None));
    }
}
