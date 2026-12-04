//! MET2a-2 (docs/process/MET2.md §12): the location comparison of wet copper,
//! 「セメント銅（湿式）」. For every candidate point of the shown region: the
//! cost of one tonne of cement copper from the wet works of the comparison's
//! size (10 t of ore a day), its atacamite from a surveyed deposit of the
//! shown region (the mine's day cost and the road freight to the candidate),
//! the sulfuric acid at the city market's average price for the works' day
//! (no freight, the coordinator's rule), the iron (scrap) at the city's pig
//! iron market price plus the road freight from the city, and the works'
//! wages, upkeep, capital and power per day.
//!
//! The works' day is run at each deposit's grade (`wet_copper_reference`): the
//! recovery of copper and the copper share of the cake depend on the grade (a
//! poor ore makes a dilute liquor while the iron's surface scales with the
//! copper), so a fixed reference day would be wrong for the surveyed ores.
//!
//! Simplifications (MET2.md §13): ore is taken from the shown region only;
//! water, the spent liquor and the tailings cost nothing; the day is run on a
//! reference acid (75 % H2SO4) and pig iron (96 % iron); the acid and iron per
//! kg of copper are the works' own (stoichiometry with the works' excess).
use std::collections::BTreeMap;

use chemifacta_core::metallurgy::lot::species_molar_mass_formula;
use chemifacta_economy::regional::works::{
    self, WetCopperReference, WorksKind, wet_copper_reference,
};
use chemifacta_logistics::NodeId;
use chemifacta_world::{DepositId, Position, Substance};

use crate::iron_site::{elements, grams, invalid, surveyed};
use crate::{RegionNumber, Result, World};

/// The comparison's plant size: ore a day (the build form's default) [暫定].
pub const COPPER_ORE_GRAMS_PER_DAY: u64 = 10_000_000;
/// The note printed with the comparison: a text key; the coordinator's
/// wording is in `game/text/ja.csv`.
pub const NOTE: &str = "location_study.wet_copper.note";

#[derive(Debug, Clone, PartialEq)]
pub struct CopperSource {
    pub region: RegionNumber,
    pub position: Position,
    pub deposit: DepositId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CopperEstimate {
    /// Silver per tonne of cement copper.
    pub total_cost_per_t: f64,
    /// `raw:ore`, `transport:ore`, `raw:sulfuric_acid`, `raw:scrap_iron`,
    /// `transport:scrap_iron`, `wages`, `upkeep`, `capital`, `power`.
    pub costs: BTreeMap<String, f64>,
    pub ore_kg_per_t: f64,
    pub acid_kg_per_t: f64,
    /// Pig iron (the iron bought), kg per tonne of cement copper.
    pub iron_kg_per_t: f64,
    /// Copper in the cement copper / copper in the ore, the works' day at this
    /// deposit's grade.
    pub recovery: f64,
    /// Copper share of the cement copper cake (by mass), the same day.
    pub copper_share: f64,
    pub cement_t_per_day: f64,
    pub source: CopperSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CopperSite {
    pub site: NodeId,
    pub position: Position,
    /// None: no surveyed atacamite reaches it by road.
    pub estimate: Option<CopperEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CopperComparison {
    /// No surveyed atacamite in the shown region, or no pig iron market.
    pub unestimated: bool,
    pub note: &'static str,
    /// Cheapest first, then by site; the sites without an estimate last.
    pub sites: Vec<CopperSite>,
}

impl World {
    /// MET2a-2: the wet copper location comparison of region `number`.
    pub fn compare_copper_sites(&self, number: RegionNumber) -> Result<CopperComparison> {
        let shown = self.region(number)?;
        let region = shown.region();
        let economy = self.economy();
        let candidates = shown.industry().site_candidates(region)?;
        let deposits: Vec<(DepositId, u64, Position)> = region
            .truth()
            .deposits()
            .iter()
            .filter_map(|d| {
                surveyed(region, d.id, Substance::Atacamite).map(|(ppm, at)| (d.id, ppm, at))
            })
            .collect();
        let pig_market = economy.pig_iron_view(number).map_err(invalid)?.is_some();
        let unestimated = deposits.is_empty() || !pig_market;
        let e = elements()?;
        let mass = |formula: &str| species_molar_mass_formula(formula, e).map_err(invalid);
        let cu = mass("Cu")?;
        let atacamite = mass("Cu2Cl(OH)3")?;
        let cu_per_atacamite = 2.0 * cu / atacamite;
        // The works' day at each deposit's grade (once per deposit): the
        // recovery, the cake's copper share, and the acid and pig iron per kg
        // of copper in the ore.
        let references: Vec<Option<WetCopperReference>> = deposits
            .iter()
            .map(|(_, ppm, _)| {
                if unestimated {
                    return Ok(None);
                }
                let grade = *ppm as f64 / 1e6 * cu_per_atacamite;
                if !grade.is_finite() || grade <= 0.0 {
                    return Ok(None);
                }
                let reference = wet_copper_reference(grade).map_err(invalid)?;
                // A deposit the works recovers (almost) no copper from has no cement
                // copper to price.
                Ok((reference.recovery > 1e-3 && reference.copper_share > 1e-3)
                    .then_some(reference))
            })
            .collect::<Result<_>>()?;
        let ore_day_kg = COPPER_ORE_GRAMS_PER_DAY as f64 / 1000.0;
        let day_cost = works::works_day_cost(
            economy,
            WorksKind::WetCopperWorks,
            COPPER_ORE_GRAMS_PER_DAY,
            false,
        )
        .map_err(invalid)?;
        let mut road = shown.industry().haul(region)?;
        let city = road.city;
        let positions: Vec<Position> = candidates.iter().map(|c| c.1).collect();
        // Road freight (silver and km per kg) from the city and from each
        // deposit to every candidate.
        let iron_freight = road.rates_from(region, city, &positions)?;
        let mut ore_freight = Vec::with_capacity(deposits.len());
        for (_, _, at) in &deposits {
            ore_freight.push(road.rates_from(region, *at, &positions)?);
        }
        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, (site, position)) in candidates.iter().enumerate() {
            let mut best: Option<CopperEstimate> = None;
            if !unestimated {
                for (di, (deposit, ppm, at)) in deposits.iter().enumerate() {
                    let Some((ore_road, _)) = ore_freight[di][ci] else {
                        continue;
                    };
                    let Some(reference) = references[di] else {
                        continue;
                    };
                    let grade = *ppm as f64 / 1e6 * cu_per_atacamite;
                    let (recovery, copper_share) = (reference.recovery, reference.copper_share);
                    let acid_per_kg_cu = reference.acid_kg_per_kg_cu;
                    let iron_per_kg_cu = reference.pig_iron_kg_per_kg_cu;
                    let cement_per_kg_ore = recovery * grade / copper_share;
                    let cement_t_per_day = cement_per_kg_ore * ore_day_kg / 1000.0;
                    let mine = shown
                        .industry()
                        .mine_day_cost(region, economy, *deposit, grams(ore_day_kg))
                        .map_err(invalid)?
                        .total()
                        / ore_day_kg;
                    // Copper in the ore for each kg of cement copper.
                    let cu_per_kg_cement = copper_share / recovery;
                    let ore_kg_per_t = 1000.0 / cement_per_kg_ore;
                    let acid_kg_per_t = 1000.0 * cu_per_kg_cement * acid_per_kg_cu;
                    let iron_kg_per_t = 1000.0 * cu_per_kg_cement * iron_per_kg_cu;
                    let acid_day_kg = ore_day_kg * grade * acid_per_kg_cu;
                    let acid_price = self.quoted_acid_price(number, acid_day_kg)?;
                    let iron_day_kg = ore_day_kg * grade * iron_per_kg_cu;
                    let iron_price = {
                        let quote = economy
                            .pig_iron_quote_in(number, iron_day_kg)
                            .map_err(invalid)?;
                        quote.base_price_per_kg * quote.demand_price_coefficient
                    };
                    let iron_road = iron_freight[ci].map_or(0.0, |(silver, _)| silver);
                    let per_t = |silver_per_day: f64| silver_per_day / cement_t_per_day;
                    let mut costs = BTreeMap::new();
                    costs.insert("raw:ore".to_owned(), ore_kg_per_t * mine);
                    costs.insert("transport:ore".to_owned(), ore_kg_per_t * ore_road);
                    costs.insert("raw:sulfuric_acid".to_owned(), acid_kg_per_t * acid_price);
                    costs.insert("raw:scrap_iron".to_owned(), iron_kg_per_t * iron_price);
                    costs.insert("transport:scrap_iron".to_owned(), iron_kg_per_t * iron_road);
                    costs.insert("wages".to_owned(), per_t(day_cost.wages));
                    costs.insert("upkeep".to_owned(), per_t(day_cost.upkeep));
                    costs.insert("capital".to_owned(), per_t(day_cost.capital));
                    costs.insert("power".to_owned(), per_t(day_cost.power));
                    let total_cost_per_t = costs.values().sum();
                    let estimate = CopperEstimate {
                        total_cost_per_t,
                        costs,
                        ore_kg_per_t,
                        acid_kg_per_t,
                        iron_kg_per_t,
                        recovery,
                        copper_share,
                        cement_t_per_day,
                        source: CopperSource {
                            region: number,
                            position: *at,
                            deposit: *deposit,
                        },
                    };
                    if best
                        .as_ref()
                        .is_none_or(|b| estimate.total_cost_per_t < b.total_cost_per_t)
                    {
                        best = Some(estimate);
                    }
                }
            }
            sites.push(CopperSite {
                site: *site,
                position: *position,
                estimate: best,
            });
        }
        sites.sort_by(|a, b| match (&a.estimate, &b.estimate) {
            (Some(x), Some(y)) => x
                .total_cost_per_t
                .total_cmp(&y.total_cost_per_t)
                .then(a.site.cmp(&b.site)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.site.cmp(&b.site),
        });
        Ok(CopperComparison {
            unestimated,
            note: NOTE,
            sites,
        })
    }
}
