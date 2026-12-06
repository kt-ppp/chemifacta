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

use super::ferm::{FermLimit, FermWorksSettings, to_region};
use super::resin::Medium;
use super::*;
use chemifacta_core::{
    food::{self, works as food_works},
    pharma::{
        self,
        works::{self as pharma_works, PharmaMake, SolventMake},
    },
    works_bridge::{Batch, Waste},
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

struct Plan2 {
    grams: u64,
    feeds: Vec<(&'static str, ItemPlan)>,
    coal_kg: f64,
    reagent_silver: u64,
    freight: f64,
}

/// Silver of a day's merchants' chemicals (the same codes at the same price).
fn merchants_silver(merchants: &[(&'static str, f64)]) -> Result<u64> {
    let settings = FermWorksSettings::bundled()?;
    let mut silver = 0u64;
    for (code, kg) in merchants {
        silver = silver
            .checked_add(charge_value(kg * settings.ferm2_price(code)?)?)
            .ok_or_else(|| error("merchant silver overflow"))?;
    }
    Ok(silver)
}

/// Run the day's chemistry on lots of the warehouse. `Ok(Err(()))`: the feed
/// is one the model refuses (the day falls short).
fn run_batch(
    state: &FermState,
    feed: &Lot,
    char_stock: Option<&Lot>,
) -> Result<std::result::Result<(Batch, Option<Lot>), ()>> {
    if let Some(make) = state.pharma {
        return match pharma_works::run_pharma(make, feed, pharma_tables()?) {
            Ok(b) => Ok(Ok((b, None))),
            Err(pharma::PharmaError::Refused(_)) => Ok(Err(())),
            Err(e) => Err(error(e)),
        };
    }
    if let Some(make) = state.solvent {
        return match pharma_works::run_solvent(make, feed, pharma_tables()?) {
            Ok(b) => Ok(Ok((b, None))),
            Err(pharma::PharmaError::Refused(_)) => Ok(Err(())),
            Err(e) => Err(error(e)),
        };
    }
    match food_works::run_refinery(feed, char_stock, food_tables()?) {
        Ok(r) => Ok(Ok((r.batch, Some(r.char_back)))),
        Err(food::FoodError::Refused(_)) => Ok(Err(())),
        Err(e) => Err(error(e)),
    }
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
        Ok(Ok(()))
    }

    /// What a day of `grams` of the main feed needs, or what falls short.
    fn ferm2_need(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
    ) -> Result<std::result::Result<Need2, FermLimit>> {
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
            return Ok(Err(limit));
        };
        let mut feeds = vec![(main, plan)];
        let mut char_preview = None;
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
                char_preview = Some(lot);
            }
        }
        let Ok((batch, _)) = run_batch(&state, &preview, char_preview.as_ref())? else {
            return Ok(Err(limit));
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
    ) -> Result<std::result::Result<Plan2, FermLimit>> {
        let pos = works.position;
        let need = match self.ferm2_need(works, grams, road, region)? {
            Ok(need) => need,
            Err(limit) => return Ok(Err(limit)),
        };
        let mut freight: f64 = need.feeds.iter().map(|(_, p)| p.freight).sum();
        let reagent_silver = merchants_silver(&need.merchants)?;
        let reagent_kg: f64 = need.merchants.iter().map(|(_, kg)| kg).sum();
        if reagent_kg > 0.0 {
            let city = road.city;
            let Some(rate) = road.per_kg(region, city, pos)? else {
                return Ok(Err(FermLimit::ReagentRoad));
            };
            freight += reagent_kg * rate;
        }
        let mut coal_kg = 0.0;
        if need.heat_j > HEAT_TRACE_J {
            let Some((combustion, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, pos)?
            else {
                return Ok(Err(FermLimit::Fuel));
            };
            coal_kg = need.heat_j / combustion;
            if coal_kg > reach + 1e-6 {
                return Ok(Err(FermLimit::Fuel));
            }
            freight += self
                .fuel_take(KilnFuel::Coal, coal_kg, road, region, pos)?
                .freight();
        }
        if need.water_kg > 0.0 && need.water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(FermLimit::Water));
        }
        if reagent_silver > available {
            return Ok(Err(FermLimit::ReagentFunds));
        }
        if reagent_silver + charge_value(freight)? > available {
            return Ok(Err(FermLimit::Funds));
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
        let (plan, limit) = {
            let mut try_day =
                |grams: u64| self.ferm2_day(works, grams, at.road, at.region, node, at.available);
            match try_day(full)? {
                Ok(plan) => (plan, None),
                Err(mut short) => {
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
                            }
                        }
                    }
                    match best {
                        Some(plan) => (plan, Some(short)),
                        None => return Ok(Err(short.reason())),
                    }
                }
            }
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
        let Ok((batch, char_back)) = run_batch(&state, &lots[main], lots.get(BONE_CHAR))? else {
            return Err(error("FERM2 works: the feed the plan took is refused"));
        };
        let settings = FermWorksSettings::bundled()?;
        let cooling = plan.grams as f64 / 1000.0
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("FERM2 works settings"))?
                .water_kg_per_kg;
        let feed_kg = lot_kg(&lots[main])?;
        let product_item = product_item(&state)?;

        // The balance of the day: what the warehouse gave and the water kept,
        // against the product, the wastes and the black; the difference is the
        // merchants'.
        let feed_refs: Vec<&Lot> = lots.values().collect();
        let mut outputs: Vec<&Lot> = vec![&batch.product];
        outputs.extend(batch.wastes.iter().map(|w| &w.lot));
        if let Some(c) = &char_back {
            outputs.push(c);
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
        if let Some(c) = char_back {
            self.store_add_at(BONE_CHAR, c, Some(pos))?;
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
        let used_kg: BTreeMap<String, f64> = merchants
            .iter()
            .map(|(c, kg)| ((*c).to_owned(), *kg))
            .collect();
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

    /// Kilograms of an item that is sold whole (the product's mass).
    pub fn ferm2_stock_kg(&self, item: &str) -> Result<f64> {
        self.works_item_kg(item)
    }
}
