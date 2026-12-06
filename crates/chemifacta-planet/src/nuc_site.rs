//! NUC1e (docs/process/NUC1e.md section 2.3): the location comparison of the
//! radioactive-ore works: process the ore at its mine, or carry it to the city.
//!
//! For every surveyed deposit of uraninite (the uranium works, and the radium
//! room on the residue of its day) or monazite (the monazite works) of the shown
//! region: the cost of a tonne of the works' main product when the works stands
//! at the deposit and when it stands at the city, from the flowsheet of
//! `chemifacta_core::nuclear::works` run on a reference of the deposit's own
//! ore (so the grade decides the ore a tonne takes), the merchants' reagents
//! at the settings' prices, the freights of ore, reagents and product, the
//! crew, the upkeep and the construction over ten years, the disposal of the
//! residue and the liquor, and the worker's year of gamma dose from the feed.
//! No fixed bonus of a place: grade, roads and prices decide.
//!
//! [simplification] The deposit's true composition is used once its uranium
//! (or cerium phosphate) grade was surveyed (LOC2's rule for a figure the
//! player has not measured is not applied to the minor parts); the radium room
//! is compared on the residue of the uranium step; a day's feed is a fixed
//! 10 t of ore.
use std::collections::BTreeMap;

use chemifacta_core::nuclear::{
    NuclideTable,
    dose::gamma_dose_rate_msv_per_h,
    radiation::RadiationTable,
    radiochem::RadioSettings,
    works::{NucFlow, NucMake, Product, run},
};
use chemifacta_economy::regional::{
    mine::ore_lot,
    works::{WorksKind, WorksSettings},
};
use chemifacta_world::{Mineral, Position, Substance};

use crate::{
    RegionNumber, Result, World,
    kiln_site::{elements, invalid, surveyed},
};

const CAPITAL_DAYS: f64 = 3650.0;
/// The feed of a day the comparison sizes the works for, kg.
pub const FEED_KG_PER_DAY: f64 = 10_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NucWorks {
    Uranium,
    Monazite,
    Radium,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NucEstimate {
    /// Silver per tonne of the works' main product (uranium yellow, thorium
    /// nitrate, or the radium-barium chloride concentrate).
    pub total_cost_per_t: f64,
    /// `reagents`, `transport:feed`, `transport:reagents`, `transport:product`,
    /// `wages`, `upkeep`, `capital`, `disposal`.
    pub costs: BTreeMap<String, f64>,
    pub feed_kg_per_t: f64,
    pub residue_kg_per_t: f64,
    /// The worker's year of external gamma dose from the feed, mSv.
    pub dose_msv_per_year: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NucSite {
    pub deposit: u64,
    pub mineral: Mineral,
    pub position: Position,
    pub works: NucWorks,
    /// The works at the deposit, and at the city; `None` where a road is missing.
    pub at_deposit: Option<NucEstimate>,
    pub at_city: Option<NucEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NucComparison {
    /// Cheapest first (the cheaper of the two placements), then by deposit.
    pub sites: Vec<NucSite>,
}

impl World {
    /// NUC1e: the radioactive-ore works location comparison of region `number`.
    pub fn compare_nuc_sites(&self, number: RegionNumber) -> Result<NucComparison> {
        let state = self.region(number)?;
        let region = state.region();
        let e = elements()?;
        let tables = (
            NuclideTable::builtin().map_err(invalid)?,
            RadiationTable::builtin().map_err(invalid)?,
            RadioSettings::builtin().map_err(invalid)?,
            NucFlow::builtin().map_err(invalid)?,
        );
        let settings = WorksSettings::bundled()?;
        let mut road = state.industry().haul(region)?;
        let city = road.city;
        let mut sites = Vec::new();
        for d in region.truth().deposits() {
            let (marker, makes): (Substance, &[NucMake]) = match d.mineral {
                Mineral::Uraninite => (Substance::Uraninite, &[NucMake::Uranium, NucMake::Radium]),
                Mineral::Monazite => (Substance::CePO4, &[NucMake::Monazite]),
                _ => continue,
            };
            if surveyed(region, d.id, marker).is_none() {
                continue;
            }
            let ore = ore_lot(region, d.id, d.mineral, &d.stock)?;
            let scale = FEED_KG_PER_DAY / ore.mass_kg(e).map_err(invalid)?;
            let ore = ore.scaled(scale);
            for &make in makes {
                let (feed, works, kind) = match make {
                    NucMake::Uranium => (ore.clone(), NucWorks::Uranium, WorksKind::UraniumWorks),
                    NucMake::Monazite => {
                        (ore.clone(), NucWorks::Monazite, WorksKind::MonaziteWorks)
                    }
                    NucMake::Radium => {
                        // The residue of a day of the uranium step.
                        let b = run(NucMake::Uranium, &ore, &tables.3, &tables.2, &tables.0, e)
                            .map_err(invalid)?;
                        let mut it = b.residues.into_iter();
                        let Some(first) = it.next() else { continue };
                        let mut lot = first;
                        for l in it {
                            lot = lot.merged(&l).map_err(invalid)?;
                        }
                        (lot, NucWorks::Radium, WorksKind::RadiumRoom)
                    }
                };
                let mut estimate = |at: Position| -> Result<Option<NucEstimate>> {
                    estimate(
                        &mut road,
                        region,
                        &tables,
                        settings,
                        self.economy(),
                        make,
                        kind,
                        &feed,
                        d.position,
                        at,
                    )
                };
                sites.push(NucSite {
                    deposit: d.id.0,
                    mineral: d.mineral,
                    position: d.position,
                    works,
                    at_deposit: estimate(d.position)?,
                    at_city: estimate(city)?,
                });
            }
        }
        let best = |s: &NucSite| {
            [&s.at_deposit, &s.at_city]
                .iter()
                .filter_map(|e| e.as_ref().map(|e| e.total_cost_per_t))
                .fold(f64::INFINITY, f64::min)
        };
        sites.sort_by(|a, b| best(a).total_cmp(&best(b)).then(a.deposit.cmp(&b.deposit)));
        Ok(NucComparison { sites })
    }
}

#[allow(clippy::too_many_arguments)]
fn estimate(
    road: &mut chemifacta_economy::regional::haul::Haul,
    region: &chemifacta_world::Region,
    tables: &(
        std::sync::Arc<NuclideTable>,
        std::sync::Arc<RadiationTable>,
        std::sync::Arc<RadioSettings>,
        std::sync::Arc<NucFlow>,
    ),
    settings: &WorksSettings,
    economy: &chemifacta_economy::Economy,
    make: NucMake,
    kind: WorksKind,
    feed: &chemifacta_core::metallurgy::lot::Lot,
    feed_at: Position,
    works_at: Position,
) -> Result<Option<NucEstimate>> {
    let e = elements()?;
    let nuc = &settings.nuc1;
    let batch = run(make, feed, &tables.3, &tables.2, &tables.0, e).map_err(invalid)?;
    let kg = |l: &chemifacta_core::metallurgy::lot::Lot| l.mass_kg(e).map_err(invalid);
    let wanted = match make {
        NucMake::Uranium => Product::UraniumYellow,
        NucMake::Monazite => Product::ThoriumNitrate,
        NucMake::Radium => Product::RadiumChloride,
    };
    let mut product_kg = 0.0;
    let mut product_rate = 0.0_f64;
    for (p, lot) in &batch.products {
        if *p == wanted {
            product_kg += kg(lot)?;
        }
        if let Some(inv) = lot.nuclides.as_deref() {
            product_rate = product_rate.max(
                gamma_dose_rate_msv_per_h(inv, &tables.0, &tables.1, nuc.work.product_distance_m)
                    .map_err(invalid)?,
            );
        }
    }
    if product_kg <= 0.0 {
        return Ok(None);
    }
    let feed_kg = kg(feed)?;
    let city = road.city;
    let (Some(r_feed), Some(r_prod)) = (
        road.per_kg(region, feed_at, works_at)?,
        road.per_kg(region, works_at, city)?,
    ) else {
        return Ok(None);
    };
    let reagent_kg: f64 = batch.reagent_kg.values().sum();
    let Some(r_reagent) = road.per_kg(region, city, works_at)? else {
        return Ok(None);
    };
    let mut reagent_silver = 0.0;
    for (formula, k) in &batch.reagent_kg {
        reagent_silver += k * nuc
            .reagent_silver_per_kg
            .get(formula)
            .copied()
            .ok_or_else(|| invalid(format!("no price for {formula}")))?;
    }
    let residue_kg: f64 = batch
        .residues
        .iter()
        .chain(batch.liquors.iter())
        .map(kg)
        .sum::<Result<f64>>()?;
    let grams = (feed_kg * 1000.0).round() as u64;
    let construction = settings.construction_silver(kind, grams)?;
    let crew = settings.crew(kind, grams)?;
    let wages = economy.labor_quote(crew)? as f64;
    // Per tonne of the product: a day's feed makes `product_kg`.
    let per_t = 1000.0 / product_kg;
    let mut costs = BTreeMap::new();
    costs.insert("reagents".to_owned(), reagent_silver * per_t);
    costs.insert("transport:feed".to_owned(), feed_kg * r_feed * per_t);
    costs.insert(
        "transport:reagents".to_owned(),
        reagent_kg * r_reagent * per_t,
    );
    costs.insert("transport:product".to_owned(), product_kg * r_prod * per_t);
    costs.insert("wages".to_owned(), wages * per_t);
    costs.insert(
        "upkeep".to_owned(),
        settings.upkeep_per_day(construction)? as f64 * per_t,
    );
    costs.insert(
        "capital".to_owned(),
        construction as f64 / CAPITAL_DAYS * per_t,
    );
    costs.insert(
        "disposal".to_owned(),
        residue_kg * nuc.disposal.silver_per_kg * per_t,
    );
    let total: f64 = costs.values().sum();
    if !total.is_finite() {
        return Ok(None);
    }
    let feed_rate = match feed.nuclides.as_deref() {
        Some(inv) => gamma_dose_rate_msv_per_h(inv, &tables.0, &tables.1, nuc.work.feed_distance_m)
            .map_err(invalid)?,
        None => 0.0,
    };
    let day_dose = feed_rate * nuc.work.feed_hours + product_rate * nuc.work.product_hours;
    Ok(Some(NucEstimate {
        total_cost_per_t: total,
        costs,
        feed_kg_per_t: feed_kg * per_t,
        residue_kg_per_t: residue_kg * per_t,
        dose_msv_per_year: day_dose * nuc.work.year_days as f64,
    }))
}
