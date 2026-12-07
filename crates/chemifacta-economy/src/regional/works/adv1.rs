//! ADV1e (docs/process/ADV1e.md): the accumulator works (蓄電池工場), the
//! photographic paper works (感光材料工場), the electric-furnace works
//! (電気炉工場) and the chlorosilane still (クロロシラン精留所).
//!
//! - The accumulator works takes the warehouse's lead and litharge, buys the
//!   oil of vitriol, pastes, assembles and forms cells with direct current.
//! - The paper works dissolves the warehouse's silver in its nitric acid, buys
//!   salt and blank paper, coats and dries the paper.
//! - The furnace works takes river sand and coke or charcoal and the direct
//!   current of a power house of its terrain cell (water wheel or steam),
//!   and makes silicon metal or silicon carbide.
//! - The chlorosilane still takes silicon metal and hydrochloric acid (or the
//!   merchants' chlorine), chlorinates and rectifies.
//!
//! - ELEC4-3: the potline takes the warehouse's alumina first and the merchants'
//!   for the rest.
//! - ELEC4-4: the alumina works takes bauxite from the yards, the warehouse's
//!   caustic soda first and the merchants' for the rest, and sends the washed
//!   red mud to the land (docs/process/ELEC4-4.md).
//!
//! The batches are the chemistry of `chemifacta_core::adv1_works`; the day's
//! merchants' chemicals, the air's oxygen and the electrodes' carbon are what
//! the outputs hold beyond the feeds (booked as external input by
//! `resin_external_inputs`). The works share `FermState` and `FermRecord`
//! with those of FERM2-3.

use super::ferm::{AdvMake, AluminaSetting, FermLimit, FermWorksSettings, to_region};
use super::power_house::{PowerPool, SupplyPart, terrain_cell};
use super::resin::{Medium, molar_kg};
use super::*;
use chemifacta_core::adv1_works::{self as adv, AdvBatch, AdvError, ChlorosilaneMake, FurnaceMake};
use chemifacta_core::bayer::{self, works as bayer_works};
use chemifacta_core::electro::aluminium::works as alu;
use chemifacta_core::works_bridge::{Output, Waste};

/// Heat below which no coal is drawn, J.
const HEAT_TRACE_J: f64 = 1e-3;
/// Mass below which a chemical is neither bought nor drawn, kg.
const MERCHANT_TRACE_KG: f64 = 1e-9;

fn medium_of(to: Waste) -> Medium {
    match to {
        Waste::River => Medium::River,
        Waste::Air => Medium::Air,
        Waste::Land => Medium::Land,
    }
}

/// The warehouse item of the main feed, and what is short without it.
fn main_item(make: AdvMake) -> (Option<&'static str>, FermLimit) {
    match make {
        AdvMake::Accumulator => (Some(LEAD_BULLION), FermLimit::Lead),
        AdvMake::PhotoPaper => (Some(SILVER_BULLION), FermLimit::Silver),
        AdvMake::SiliconMetal | AdvMake::SiliconCarbide => (None, FermLimit::Sand),
        AdvMake::ChlorosilaneHcl | AdvMake::ChlorosilaneChlorine => {
            (Some(SILICON_METAL), FermLimit::SiliconMetal)
        }
        // The potline's alumina is the warehouse's or the merchants': never short.
        AdvMake::Aluminium => (None, FermLimit::Power),
        // ELEC4-4: the bauxite comes from the yards.
        AdvMake::Alumina => (None, FermLimit::Bauxite),
    }
}

fn furnace_make(make: AdvMake) -> FurnaceMake {
    match make {
        AdvMake::SiliconCarbide => FurnaceMake::Carbide,
        _ => FurnaceMake::Metal,
    }
}

fn chlorosilane_make(make: AdvMake) -> ChlorosilaneMake {
    match make {
        AdvMake::ChlorosilaneChlorine => ChlorosilaneMake::Chlorine,
        _ => ChlorosilaneMake::Hcl,
    }
}

/// What a day's lots make, or `None` when the model refuses the feeds.
fn run_batch(make: AdvMake, main: &Lot, second: Option<&Lot>) -> Result<Option<AdvBatch>> {
    let e = elements()?;
    let r = match make {
        AdvMake::Aluminium | AdvMake::Alumina => {
            return Err(error("the potline and the Bayer works have their own days"));
        }
        AdvMake::Accumulator => {
            adv::run_accumulator(main, second.ok_or_else(|| error("litharge"))?, e)
        }
        AdvMake::PhotoPaper => adv::run_photo(main, second.ok_or_else(|| error("acid"))?, e),
        AdvMake::SiliconMetal | AdvMake::SiliconCarbide => adv::run_furnace(
            main,
            second.ok_or_else(|| error("carbon"))?,
            furnace_make(make),
            e,
        ),
        AdvMake::ChlorosilaneHcl | AdvMake::ChlorosilaneChlorine => adv::run_chlorosilane(
            main,
            second.ok_or_else(|| error("reagent"))?,
            chlorosilane_make(make),
            e,
        ),
    };
    match r {
        Ok(b) => Ok(Some(b)),
        Err(AdvError::Refused(_)) => Ok(None),
        Err(e) => Err(error(e)),
    }
}

/// The merchants' chlorine as a lot of `kg`.
fn chlorine_lot(kg: f64) -> Result<Lot> {
    let mol = kg
        / chemifacta_core::metallurgy::lot::species_molar_mass_formula("Cl2", elements()?)
            .map_err(error)?;
    Ok(Lot::new(
        "material.chlorine",
        "merchant",
        vec![chemifacta_core::metallurgy::lot::Component::Chemical {
            record: "substance.chlorine".into(),
            formula: "Cl2".into(),
            phase: "g".into(),
            mol,
        }],
    ))
}

/// ELEC4-3: the day of the potline that taps `kg` of aluminium, as a batch of the
/// advanced-materials works.
fn potline_batch(kg: f64) -> Result<AdvBatch> {
    let b = alu::run_potline(kg, elements()?).map_err(error)?;
    Ok(AdvBatch {
        products: b.products,
        wastes: b.wastes,
        merchants: b.merchants,
        kept_water_kg: 0.0,
        cooling_water_kg: 0.0,
        heat_j: 0.0,
        electric_j: b.electric_j,
        vats: b.pots,
    })
}

/// ELEC4-4: the day of the Bayer works that digests `ore` with the caustic lots of
/// the warehouse, as a batch of the advanced-materials works.
fn bayer_batch(
    ore: &Lot,
    own: &[&Lot],
    setting: Option<AluminaSetting>,
) -> Result<Option<AdvBatch>> {
    let setting = match setting {
        Some(s) => s.model(),
        None => bayer_works::Setting::standard().map_err(|e| error(format!("{e:?}")))?,
    };
    let day = match bayer_works::run_day(ore, own, setting, elements()?) {
        Ok(day) => day,
        // An ore the model does not take, or a circuit that gives nothing back.
        Err(bayer::Error::Material | bayer::Error::Input(_) | bayer::Error::Range(_)) => {
            return Ok(None);
        }
        Err(e) => return Err(error(format!("{e:?}"))),
    };
    let mut merchants = Vec::new();
    if day.merchant_naoh_kg > MERCHANT_TRACE_KG {
        merchants.push((bayer_works::SODA_CODE, day.merchant_naoh_kg));
    }
    Ok(Some(AdvBatch {
        products: vec![(ALUMINA, day.alumina)],
        wastes: vec![
            Output {
                port: bayer_works::MUD_PORT.into(),
                to: Waste::Land,
                lot: day.mud,
            },
            Output {
                port: bayer_works::VAPOUR_PORT.into(),
                to: Waste::Air,
                lot: day.vapour,
            },
        ],
        merchants,
        kept_water_kg: day.wash_water_kg,
        cooling_water_kg: day.cooling_water_kg,
        heat_j: day.report.energy.fuel_j,
        electric_j: 0.0,
        vats: 1.0,
    }))
}

/// What a day asks of the works.
struct Need {
    feeds: Vec<(&'static str, ItemPlan)>,
    /// River sand drawn from the furnace yards, with its freight (silver).
    sand: Option<Draw>,
    heat_j: f64,
    electric_kwh: f64,
    water_kg: f64,
    merchants: Vec<(&'static str, f64)>,
}

struct Plan {
    grams: u64,
    feeds: Vec<(&'static str, ItemPlan)>,
    sand: Option<Draw>,
    carbon_item: Option<&'static str>,
    coal_kg: f64,
    electric_kwh: f64,
    power_parts: Vec<(SupplyPart, f64)>,
    reagent_silver: u64,
    freight: f64,
}

/// Silver of a day's merchants' chemicals.
fn merchants_silver(prices: &WorksInputPrices, merchants: &[(&'static str, f64)]) -> Result<u64> {
    let mut silver = 0u64;
    for (code, kg) in merchants {
        silver = silver
            .checked_add(charge_value(kg * prices.ferm2_price(code)?)?)
            .ok_or_else(|| error("merchant silver overflow"))?;
    }
    Ok(silver)
}

impl RegionalIndustry {
    /// ELEC4-4: the potline's alumina from the warehouse, as far as it goes: the
    /// plan, and what the merchants still bring.
    fn own_alumina(
        &self,
        merchants: &mut Vec<(&'static str, f64)>,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<Vec<(&'static str, ItemPlan)>> {
        let Some((_, need)) = merchants.iter_mut().find(|m| m.0 == alu::ALUMINA_CODE) else {
            return Ok(Vec::new());
        };
        if self.works_item_kg(ALUMINA)? <= MERCHANT_TRACE_KG {
            return Ok(Vec::new());
        }
        let plan = self.plan_item(road, region, ALUMINA, *need, to)?;
        if plan.kg <= MERCHANT_TRACE_KG {
            return Ok(Vec::new());
        }
        *need = (*need - plan.kg).max(0.0);
        merchants.retain(|m| m.1 > MERCHANT_TRACE_KG);
        Ok(vec![(ALUMINA, plan)])
    }

    /// ELEC4-4: the warehouse's caustic soda toward `need_kg` of NaOH (the solid
    /// soda first, then the cell liquor): the plans and their lots.
    #[allow(clippy::type_complexity)]
    fn own_caustic(
        &self,
        need_kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<(Vec<(&'static str, ItemPlan)>, Vec<Lot>)> {
        let (mut plans, mut lots) = (Vec::new(), Vec::new());
        let mut left = need_kg;
        for item in [CAUSTIC_SODA, CAUSTIC_LIQUOR] {
            if left <= need_kg * 1e-9 || self.works_item_kg(item)? <= MERCHANT_TRACE_KG {
                continue;
            }
            let fraction = self.caustic_naoh_kg(item)? / self.works_item_kg(item)?;
            if fraction <= 0.0 {
                continue;
            }
            let plan = self.plan_item(road, region, item, left / fraction, to)?;
            if plan.kg <= MERCHANT_TRACE_KG {
                continue;
            }
            let Some(lot) = self.dry_store_take(item, plan.kg)? else {
                continue;
            };
            left -= plan.kg * fraction;
            plans.push((item, plan));
            lots.push(lot);
        }
        Ok((plans, lots))
    }

    /// The carbon the furnace burns: coke first, else charcoal.
    fn adv1_carbon_item(&self) -> Result<Option<&'static str>> {
        for item in [COKE, CHARCOAL] {
            if self.works_item_kg(item)? > 0.0 {
                return Ok(Some(item));
            }
        }
        Ok(None)
    }

    pub(super) fn adv1_works_ready(
        &self,
        works: &Works,
        region: &Region,
        pool: &PowerPool,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .ferm
            .ok_or_else(|| error("ADV1 works without its settings"))?;
        let make = state
            .adv
            .ok_or_else(|| error("ADV1 works without its make"))?;
        let held = |item: &str| -> Result<bool> { Ok(self.works_item_kg(item)? > 0.0) };
        match make {
            AdvMake::Accumulator => {
                if !held(LEAD_BULLION)? {
                    return Ok(Err(WorksReason::NoLeadFeed));
                }
                if !held(LITHARGE)? {
                    return Ok(Err(WorksReason::NoLithargeFeed));
                }
            }
            AdvMake::PhotoPaper => {
                if !held(SILVER_BULLION)? {
                    return Ok(Err(WorksReason::NoSilverFeed));
                }
                if !held(NITRIC_ACID)? {
                    return Ok(Err(WorksReason::NoNitricAcidFeed));
                }
            }
            AdvMake::Aluminium => {
                let cell = terrain_cell(region, works.position)?;
                if pool.plan(cell, 1.0, 24.0)?.hours <= 0.0 {
                    return Ok(Err(WorksReason::NoPower));
                }
            }
            AdvMake::Alumina => {
                if self.furnace_lots(bayer::BAUXITE).is_empty() {
                    return Ok(Err(WorksReason::NoBauxite));
                }
            }
            AdvMake::SiliconMetal | AdvMake::SiliconCarbide => {
                if self.furnace_lots(SAND_MATERIAL).is_empty() {
                    return Ok(Err(WorksReason::NoSand));
                }
                if self.adv1_carbon_item()?.is_none() {
                    return Ok(Err(WorksReason::NoCarbonFeed));
                }
                let cell = terrain_cell(region, works.position)?;
                if pool.plan(cell, 1.0, 24.0)?.hours <= 0.0 {
                    return Ok(Err(WorksReason::NoPower));
                }
            }
            AdvMake::ChlorosilaneHcl | AdvMake::ChlorosilaneChlorine => {
                if !held(SILICON_METAL)? {
                    return Ok(Err(WorksReason::NoSiliconMetalFeed));
                }
                if make == AdvMake::ChlorosilaneHcl && !held(HYDROCHLORIC_ACID)? {
                    return Ok(Err(WorksReason::NoHydrochloricAcidFeed));
                }
            }
        }
        Ok(Ok(()))
    }

    /// The previews of the day's two feeds: (main lot, second lot, the item
    /// plans, the sand draw, the carbon item).
    #[allow(clippy::type_complexity)]
    fn adv1_previews(
        &self,
        make: AdvMake,
        kg: f64,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<
        std::result::Result<
            (
                Lot,
                Option<Lot>,
                Vec<(&'static str, ItemPlan)>,
                Option<Draw>,
                Option<&'static str>,
            ),
            FermLimit,
        >,
    > {
        let e = elements()?;
        if matches!(make, AdvMake::Aluminium | AdvMake::Alumina) {
            return Err(error(
                "the potline and the Bayer works have no feed previews",
            ));
        }
        let (item, limit) = main_item(make);
        let mut feeds = Vec::new();
        let mut sand = None;
        let main = match item {
            Some(item) => {
                let Some((plan, lot)) = self.preview_feed(item, kg, road, to_region(region), to)?
                else {
                    return Ok(Err(limit));
                };
                feeds.push((item, plan));
                lot
            }
            None => {
                let d = self.draw(SAND_MATERIAL, kg, road, region, to)?;
                if d.kg + 1e-9 < kg {
                    return Ok(Err(FermLimit::Sand));
                }
                let lot = d.lot.clone().ok_or_else(|| error("sand draw"))?;
                sand = Some(d);
                lot
            }
        };
        // The second feed: its kilograms from the stored lot's composition.
        let (second_item, second_kg, second_limit, carbon_item): (
            Option<&'static str>,
            f64,
            FermLimit,
            Option<&'static str>,
        ) = match make {
            AdvMake::Accumulator => {
                let Some(sample) = self.works_store.get(LITHARGE) else {
                    return Ok(Err(FermLimit::Litharge));
                };
                let kg2 = match adv::accumulator_litharge_kg(&main, sample, e) {
                    Ok(k) => k,
                    Err(AdvError::Refused(_)) => return Ok(Err(FermLimit::Litharge)),
                    Err(err) => return Err(error(err)),
                };
                (Some(LITHARGE), kg2, FermLimit::Litharge, None)
            }
            AdvMake::PhotoPaper => {
                let Some(sample) = self.works_store.get(NITRIC_ACID) else {
                    return Ok(Err(FermLimit::NitricAcid));
                };
                let mol = match adv::silver_mol_of(&main, e) {
                    Ok(m) => m,
                    Err(_) => return Ok(Err(FermLimit::Silver)),
                };
                let kg2 = match adv::photo_nitric_kg(mol, sample, e) {
                    Ok(k) => k,
                    Err(AdvError::Refused(_)) => return Ok(Err(FermLimit::NitricAcid)),
                    Err(err) => return Err(error(err)),
                };
                (Some(NITRIC_ACID), kg2, FermLimit::NitricAcid, None)
            }
            AdvMake::SiliconMetal | AdvMake::SiliconCarbide => {
                let Some(citem) = self.adv1_carbon_item()? else {
                    return Ok(Err(FermLimit::Carbon));
                };
                let sample = self
                    .works_store
                    .get(citem)
                    .ok_or_else(|| error("carbon sample"))?;
                let kg2 = match adv::furnace_carbon_kg(&main, sample, furnace_make(make), e) {
                    Ok(k) => k,
                    Err(AdvError::Refused(_)) => return Ok(Err(FermLimit::Carbon)),
                    Err(err) => return Err(error(err)),
                };
                (Some(citem), kg2, FermLimit::Carbon, Some(citem))
            }
            AdvMake::ChlorosilaneHcl => {
                let Some(sample) = self.works_store.get(HYDROCHLORIC_ACID) else {
                    return Ok(Err(FermLimit::HydrochloricAcid));
                };
                let kg2 = match adv::chlorosilane_reagent_kg(
                    &main,
                    Some(sample),
                    ChlorosilaneMake::Hcl,
                    e,
                ) {
                    Ok(k) => k,
                    Err(AdvError::Refused(_)) => return Ok(Err(FermLimit::HydrochloricAcid)),
                    Err(err) => return Err(error(err)),
                };
                (
                    Some(HYDROCHLORIC_ACID),
                    kg2,
                    FermLimit::HydrochloricAcid,
                    None,
                )
            }
            AdvMake::ChlorosilaneChlorine => {
                let kg2 = match adv::chlorosilane_reagent_kg(
                    &main,
                    None,
                    ChlorosilaneMake::Chlorine,
                    e,
                ) {
                    Ok(k) => k,
                    Err(AdvError::Refused(_)) => return Ok(Err(FermLimit::SiliconMetal)),
                    Err(err) => return Err(error(err)),
                };
                return Ok(Ok((main, Some(chlorine_lot(kg2)?), feeds, sand, None)));
            }
            AdvMake::Aluminium | AdvMake::Alumina => {
                return Err(error("the potline and the Bayer works have no second feed"));
            }
        };
        let item2 = second_item.ok_or_else(|| error("second feed"))?;
        let Some((plan, lot)) = self.preview_feed(item2, second_kg, road, to_region(region), to)?
        else {
            return Ok(Err(second_limit));
        };
        feeds.push((item2, plan));
        Ok(Ok((main, Some(lot), feeds, sand, carbon_item)))
    }

    /// What a day of `grams` of the main feed needs, or what falls short.
    #[allow(clippy::type_complexity)]
    fn adv1_need(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
    ) -> Result<std::result::Result<(Need, Option<&'static str>), FermLimit>> {
        let settings = FermWorksSettings::bundled()?;
        let to = works.position;
        let kg = grams as f64 / 1000.0;
        let cooling = kg
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("ADV1 works settings"))?
                .water_kg_per_kg;
        let state = works
            .ferm
            .ok_or_else(|| error("ADV1 works without its settings"))?;
        let make = state
            .adv
            .ok_or_else(|| error("ADV1 works without its make"))?;
        let (_, limit) = main_item(make);
        if make == AdvMake::Aluminium {
            let mut batch = potline_batch(kg)?;
            let feeds = self.own_alumina(&mut batch.merchants, road, region, to)?;
            return Ok(Ok((
                Need {
                    feeds,
                    sand: None,
                    heat_j: batch.heat_j,
                    electric_kwh: batch.electric_j / 3.6e6,
                    water_kg: cooling,
                    merchants: batch.merchants,
                },
                None,
            )));
        }
        if make == AdvMake::Alumina {
            let draw = self.draw(bayer::BAUXITE, kg, road, region, to)?;
            if draw.kg + 1e-9 < kg {
                return Ok(Err(FermLimit::Bauxite));
            }
            let ore = draw.lot.clone().ok_or_else(|| error("bauxite draw"))?;
            let Some(alone) = bayer_batch(&ore, &[], state.alumina)? else {
                return Ok(Err(limit));
            };
            let soda: f64 = alone.merchants.iter().map(|m| m.1).sum();
            let (feeds, lots) = self.own_caustic(soda, road, region, to)?;
            let refs: Vec<&Lot> = lots.iter().collect();
            let Some(batch) = bayer_batch(&ore, &refs, state.alumina)? else {
                return Ok(Err(limit));
            };
            return Ok(Ok((
                Need {
                    feeds,
                    sand: Some(draw),
                    heat_j: batch.heat_j,
                    electric_kwh: 0.0,
                    water_kg: cooling + batch.cooling_water_kg + batch.kept_water_kg,
                    merchants: batch.merchants,
                },
                None,
            )));
        }
        let (main, second, feeds, sand, carbon_item) =
            match self.adv1_previews(make, kg, road, region, to)? {
                Ok(p) => p,
                Err(l) => return Ok(Err(l)),
            };
        let Some(batch) = run_batch(make, &main, second.as_ref())? else {
            return Ok(Err(limit));
        };
        Ok(Ok((
            Need {
                feeds,
                sand,
                heat_j: batch.heat_j,
                electric_kwh: batch.electric_j / 3.6e6,
                water_kg: cooling + batch.cooling_water_kg + batch.kept_water_kg,
                merchants: batch.merchants,
            },
            carbon_item,
        )))
    }

    #[allow(clippy::too_many_arguments)]
    fn adv1_day(
        &self,
        works: &Works,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
        pool: &PowerPool,
    ) -> Result<std::result::Result<Plan, FermLimit>> {
        let pos = works.position;
        let (need, carbon_item) = match self.adv1_need(works, grams, road, region)? {
            Ok(n) => n,
            Err(limit) => return Ok(Err(limit)),
        };
        let mut freight: f64 = need.feeds.iter().map(|(_, p)| p.freight).sum();
        if let Some(d) = &need.sand {
            freight += d.freight(1.0);
        }
        let reagent_silver = merchants_silver(&self.input_prices()?, &need.merchants)?;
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
        let mut power_parts = Vec::new();
        if need.electric_kwh > 1e-9 {
            let cell = terrain_cell(region, pos)?;
            let plan = pool.plan(cell, need.electric_kwh / 24.0, 24.0)?;
            if plan.hours + 1e-6 < 24.0 {
                return Ok(Err(FermLimit::Power));
            }
            for part in plan.parts {
                let supply = &pool.supplies[part.index];
                let mut fuel_kg = 0.0;
                if part.steam_kg > 0.0 {
                    let ph_pos = self.works[&supply.id].position;
                    let Some((comb, reach)) =
                        self.fuel_supply(supply.fuel, road, region, ph_pos)?
                    else {
                        return Ok(Err(FermLimit::Fuel));
                    };
                    fuel_kg = Self::steam_fuel_kg(part.steam_kg, comb)?;
                    if fuel_kg > reach + 1e-6 {
                        return Ok(Err(FermLimit::Fuel));
                    }
                    freight += self
                        .fuel_take(supply.fuel, fuel_kg, road, region, ph_pos)?
                        .freight();
                }
                power_parts.push((part, fuel_kg));
            }
        }
        if need.water_kg > 0.0 && need.water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(FermLimit::Water));
        }
        if !power_parts.is_empty()
            && !self.day_water_fits(
                pool,
                &power_parts,
                (node, need.water_kg.ceil().max(1.0) as u64),
            )?
        {
            return Ok(Err(FermLimit::Water));
        }
        if reagent_silver > available {
            return Ok(Err(FermLimit::ReagentFunds));
        }
        if reagent_silver + charge_value(freight)? > available {
            return Ok(Err(FermLimit::Funds));
        }
        Ok(Ok(Plan {
            grams,
            feeds: need.feeds,
            sand: need.sand,
            carbon_item,
            coal_kg,
            electric_kwh: need.electric_kwh,
            power_parts,
            reagent_silver,
            freight,
        }))
    }

    /// One day of an ADV1e works.
    pub(super) fn step_adv1_works(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
        pool: &mut PowerPool,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let pos = works.position;
        let node = self.water_node_at_works(pos)?;
        let full = works.grams_per_day;
        let (plan, limit) = {
            let mut try_day = |grams: u64| {
                self.adv1_day(works, grams, at.road, at.region, node, at.available, pool)
            };
            match try_day(full)? {
                Ok(plan) => (plan, None),
                Err(mut short) => {
                    let (mut low, mut high) = (0, full);
                    let mut best: Option<Plan> = None;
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
            .ok_or_else(|| error("ADV1 works without its settings"))?;
        let make = state
            .adv
            .ok_or_else(|| error("ADV1 works without its make"))?;

        // Take the feeds the plan found.
        let mut lots: Vec<(&'static str, Lot)> = Vec::new();
        for (item, item_plan) in &plan.feeds {
            let lot = self
                .store_take_parts(item, &item_plan.parts)?
                .ok_or_else(|| error(format!("ADV1 works {item}")))?;
            lots.push((item, lot));
        }
        let settings = FermWorksSettings::bundled()?;
        let cooling = plan.grams as f64 / 1000.0
            * settings
                .plant(works.kind)
                .ok_or_else(|| error("ADV1 works settings"))?
                .water_kg_per_kg;
        // The batch of the day, the lots the warehouse gave (the day's balance counts them)
        // and the main feed's mass.
        // ELEC4: the chemicals the warehouse's stock gave toward the merchants' (pure kg).
        let mut own_kg: BTreeMap<String, f64> = BTreeMap::new();
        let (batch, feed_lots, feed_kg): (AdvBatch, Vec<Lot>, f64) = if make == AdvMake::Aluminium {
            // Alumina from the warehouse or the merchants; cryolite, aluminium fluoride
            // and carbon anodes are the merchants' (the balance below counts the
            // elements the warehouse did not give as the works' external input).
            let mut batch = potline_batch(plan.grams as f64 / 1000.0)?;
            let alumina_kg = batch
                .merchants
                .iter()
                .find(|(code, _)| *code == alu::ALUMINA_CODE)
                .map_or(0.0, |(_, kg)| *kg);
            let feed_lots: Vec<Lot> = lots.iter().map(|(_, l)| l.clone()).collect();
            let own: f64 = feed_lots.iter().map(lot_kg).sum::<Result<f64>>()?;
            if own > 0.0 {
                own_kg.insert(alu::ALUMINA_CODE.to_owned(), own);
                for m in &mut batch.merchants {
                    if m.0 == alu::ALUMINA_CODE {
                        m.1 = (m.1 - own).max(0.0);
                    }
                }
                batch.merchants.retain(|m| m.1 > MERCHANT_TRACE_KG);
            }
            (batch, feed_lots, alumina_kg)
        } else if make == AdvMake::Alumina {
            let draw = plan
                .sand
                .as_ref()
                .ok_or_else(|| error("alumina works ore"))?;
            let ore = self
                .take_draw(draw, 1.0)?
                .ok_or_else(|| error("alumina works ore"))?;
            // The yard's ore comes into the works' account.
            self.works_account.inputs.add_lot(&ore)?;
            let refs: Vec<&Lot> = lots.iter().map(|(_, l)| l).collect();
            let Some(batch) = bayer_batch(&ore, &refs, state.alumina)? else {
                return Err(error("alumina works: the ore the plan took is refused"));
            };
            let mut own = 0.0;
            for lot in &refs {
                let mol: f64 = lot
                    .components
                    .iter()
                    .map(|c| match c {
                        Component::Chemical { formula, mol, .. } if formula == "OH-" => *mol,
                        _ => 0.0,
                    })
                    .sum();
                own += mol * molar_kg("NaOH")?;
            }
            if own > 0.0 {
                own_kg.insert(bayer_works::SODA_CODE.to_owned(), own);
            }
            let feed_kg = lot_kg(&ore)?;
            let mut feed_lots = vec![ore];
            feed_lots.extend(refs.into_iter().cloned());
            (batch, feed_lots, feed_kg)
        } else {
            let main_lot: Lot = match &plan.sand {
                Some(draw) => {
                    let lot = self
                        .take_draw(draw, 1.0)?
                        .ok_or_else(|| error("ADV1 works sand"))?;
                    // The yard's sand comes into the works' account.
                    self.works_account.inputs.add_lot(&lot)?;
                    lot
                }
                None => lots
                    .first()
                    .map(|(_, l)| l.clone())
                    .ok_or_else(|| error("ADV1 works main feed"))?,
            };
            let second_lot: Option<Lot> = match make {
                AdvMake::ChlorosilaneChlorine => None,
                AdvMake::SiliconMetal | AdvMake::SiliconCarbide => {
                    lots.first().map(|(_, l)| l.clone())
                }
                _ => lots.get(1).map(|(_, l)| l.clone()),
            };
            let second_lot = match (make, second_lot) {
                (AdvMake::ChlorosilaneChlorine, _) => {
                    let e = elements()?;
                    let kg = adv::chlorosilane_reagent_kg(
                        &main_lot,
                        None,
                        ChlorosilaneMake::Chlorine,
                        e,
                    )
                    .map_err(error)?;
                    Some(chlorine_lot(kg)?)
                }
                (_, l) => l,
            };
            let Some(batch) = run_batch(make, &main_lot, second_lot.as_ref())? else {
                return Err(error("ADV1 works: the feed the plan took is refused"));
            };
            let feed_kg = lot_kg(&main_lot)?;

            // The balance of the day: what the warehouse gave and the water kept,
            // against the products and the wastes; the difference is the
            // merchants', the air's and the electrodes'.
            let mut feed_lots = vec![main_lot];
            if let Some(s) = second_lot
                && make != AdvMake::ChlorosilaneChlorine
            {
                feed_lots.push(s);
            }
            (batch, feed_lots, feed_kg)
        };
        let feed_refs: Vec<&Lot> = feed_lots.iter().collect();
        let mut outputs: Vec<&Lot> = batch.products.iter().map(|p| &p.1).collect();
        outputs.extend(batch.wastes.iter().map(|w| &w.lot));
        self.resin_external_inputs(
            &feed_refs,
            &outputs,
            &[],
            batch.kept_water_kg,
            "ADV1 works",
            None,
        )?;
        let AdvBatch {
            products,
            wastes,
            merchants,
            kept_water_kg,
            cooling_water_kg,
            ..
        } = batch;
        let mut released_kg: BTreeMap<String, f64> = BTreeMap::new();
        for w in wastes {
            let kg =
                self.resin_waste(works, node, &w.port, medium_of(w.to), w.lot, day, emissions)?;
            *released_kg.entry(w.port).or_default() += kg;
        }
        let mut outputs_kg: BTreeMap<String, f64> = BTreeMap::new();
        for (item, lot) in products {
            *outputs_kg.entry(item.to_owned()).or_default() += lot_kg(&lot)?;
            self.store_add_at(item, lot, Some(pos))?;
        }

        // The direct current: the power houses' fuel and water.
        for (part, fuel_kg) in &plan.power_parts {
            self.run_supply(pool, part, *fuel_kg, at.road, at.region)?;
        }
        // The heat the works asked for: coal.
        let mut coal_kg = 0.0;
        if plan.coal_kg > 0.0 {
            let draw = self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, pos)?;
            let coal = self
                .take_fuel(&draw)?
                .ok_or_else(|| error("ADV1 works coal"))?;
            coal_kg = lot_kg(&coal)?;
            self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        }
        let parcel = self.draw_river(node, cooling + cooling_water_kg + kept_water_kg)?;
        let water_t = self.return_river(
            works,
            node,
            parcel,
            kept_water_kg,
            "adv1-works-water",
            day,
            emissions,
        )?;
        let mut used_kg: BTreeMap<String, f64> = merchants
            .iter()
            .map(|(c, kg)| ((*c).to_owned(), *kg))
            .collect();
        // The first warehouse lot is the main feed (`feed_kg`); the potline's
        // alumina is in `own_kg`.
        if make != AdvMake::Aluminium {
            for (item, lot) in lots.iter().skip(usize::from(plan.sand.is_none())) {
                used_kg.insert((*item).to_owned(), lot_kg(lot)?);
            }
        }
        let record = FermRecord {
            feed_kg,
            used_kg,
            coal_kg,
            water_t,
            released_kg,
            reagent_silver: plan.reagent_silver,
            own_kg,
            strength: 0.0,
            beer_ethanol_fraction: 0.0,
            electric_kwh: plan.electric_kwh,
            limit,
        };
        let _ = plan.carbon_item;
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

    /// Whether the warehouse's lot of an ADV1e product item meets the
    /// standard of its ware (the buyers' test by the true composition).
    pub fn adv1_stock_meets_spec(&self, item: &str) -> Result<bool> {
        let Some(lot) = self.works_store.get(item) else {
            return Ok(false);
        };
        let e = elements()?;
        match item {
            ACCUMULATOR => adv::accumulator_meets_spec(lot).map_err(error),
            PHOTO_PAPER => adv::photo_meets_spec(lot, e).map_err(error),
            SILICON_METAL => {
                Ok(adv::metal_silicon_share(lot, e).map_err(error)? >= adv::vat::METAL_SI_MIN)
            }
            SILICON_CARBIDE => {
                Ok(adv::carbide_share(lot, e).map_err(error)? >= adv::vat::CARBIDE_SIC_MIN)
            }
            ALUMINIUM => {
                Ok(alu::ingot_aluminium_share(lot, e).map_err(error)? >= alu::INGOT_AL_MIN)
            }
            CHLOROSILANE => {
                Ok(adv::chlorosilane_impurity_share(lot, e).map_err(error)?
                    <= adv::vat::IMPURITY_MAX)
            }
            _ => Err(error("not an ADV1e product")),
        }
    }

    /// The shipping inspection of an ADV1e ware: refused unless it meets the
    /// standard.
    pub fn inspect_adv1_stock(&self, item: &str, empty: WorksRefusal) -> Result<()> {
        if self.works_item_kg(item)? <= 0.0 {
            return Err(refusal(empty));
        }
        if self.adv1_stock_meets_spec(item)? {
            Ok(())
        } else {
            Err(refusal(WorksRefusal::OffSpecification))
        }
    }
}
