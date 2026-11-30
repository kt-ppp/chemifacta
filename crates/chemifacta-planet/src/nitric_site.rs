//! HP1e-2 (docs/design/hp1e-nitric.md decision 4): the location comparison of
//! nitric acid (「硝酸（硝石のレトルト）」「硝酸（アンモニアの酸化）」), per
//! tonne of pure HNO3.
//!
//! At every candidate point of the shown region a works of 1 t of HNO3 a day
//! [provisional] with its default towers, no soda tower:
//! - retort: soda nitre at the shown city merchants' price (hauled from the
//!   city), the sulfuric acid at the city's ECON2b price of that day (62.3 %
//!   acid hauled from the city or from a lead chamber, as superphosphate), the
//!   coal of the furnace and of boiling the acid down to 92 % (a surveyed
//!   coal deposit);
//! - oxidation: ammonia at the city's merchant price of that day (ECON2b; the
//!   liquid hauled from the city or from an ammonia works), the gauze;
//!   both with the crew, upkeep, construction over 10 years and the acid's
//!   freight to the shown city.
//!
//! Simplifications: water is free; the nitre cake is not carried or sold.

use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::nitric::{
    SulfuricAcid, molar_mass_kg,
    plant::{self, NitricMethod, PlantConditions},
};
use chemifacta_economy::{
    ChemicalMarketSettings, MerchantChemical,
    regional::works::{KilnFuel, NitricSettings, NitricWorksInput, WorksKind, WorksSettings},
};
use chemifacta_world::Position;

use crate::{
    IronSource, RegionNumber, Result, World,
    fertilizer_site::{
        CHAMBER_ACID_FRACTION, CostAccumulator, DeliveryGraph, TaggedSource, acid_sources,
    },
    kiln_site::{collect_kiln_sources, elements, fuel_unit_cost, invalid},
};

/// The compared works' size, g of HNO3 a day [provisional].
const COMPARED_GRAMS_PER_DAY: u64 = 1_000_000;
/// Construction spread over 10 years, as the other studies.
const CAPITAL_DAYS: f64 = 3650.0;

/// The works an estimate is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NitricDesign {
    pub grams_per_day: u64,
    pub works: NitricWorksInput,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NitricEstimate {
    /// Silver per tonne of pure HNO3.
    pub total_cost_per_t: f64,
    /// `raw:nitre`, `raw:sulfuric_acid`, `raw:ammonia`, `fuel:coal`,
    /// `transport:<material>`, `wages`, `upkeep` (with the gauze), `capital`.
    pub costs: BTreeMap<String, f64>,
    pub design: NitricDesign,
    /// Mass fraction of HNO3 in the acid.
    pub mass_fraction: f64,
    pub coal_t_per_t: f64,
    pub legs: Vec<crate::FertilizerLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NitricSite {
    pub site: u64,
    pub position: Position,
    pub estimate: Option<NitricEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NitricComparison {
    pub method: NitricMethod,
    /// No surveyed coal for the retort's furnace.
    pub unestimated: bool,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<NitricSite>,
}

/// What a day of the compared works takes, kg.
struct Day {
    nitre_kg: f64,
    h2so4_kg: f64,
    ammonia_kg: f64,
    /// Furnace and pan heat, J (the retort's coal).
    coal_heat_j: f64,
    product_kg: f64,
    mass_fraction: f64,
}

fn day_of(method: NitricMethod, input: NitricWorksInput) -> Result<Day> {
    let e = elements()?;
    let t = plant::template(PlantConditions {
        method,
        towers: input.towers,
        water_c: input.water_c,
    })
    .map_err(invalid)?;
    let kg = COMPARED_GRAMS_PER_DAY as f64 / 1000.0;
    let m = |f: &str| molar_mass_kg(f, e).map_err(invalid);
    let h2so4_mol = t.sulfuric_acid_mol * kg;
    let mut coal_heat_j = 0.0;
    if method == NitricMethod::Retort {
        // The warehouse's chamber acid, boiled down to the charge.
        let acid_kg = h2so4_mol * m("H2SO4")?;
        let water_kg = acid_kg * (1.0 - CHAMBER_ACID_FRACTION) / CHAMBER_ACID_FRACTION;
        let boiled = plant::concentrate(
            &SulfuricAcid {
                sulfuric_acid: h2so4_mol,
                water: water_kg / m("H2O")?,
            },
            e,
        )
        .map_err(invalid)?;
        coal_heat_j = (boiled.heat_j + t.pot_heat_j * kg)
            / plant::plant_params()
                .map_err(invalid)?
                .retort
                .furnace_efficiency;
    }
    Ok(Day {
        nitre_kg: t.nitre_mol * kg * m("NaNO3")?,
        h2so4_kg: h2so4_mol * m("H2SO4")?,
        ammonia_kg: t.ammonia_mol * kg * m("NH3")?,
        coal_heat_j,
        product_kg: t.product.mass_kg(e).map_err(invalid)? * kg,
        mass_fraction: t.product_strength(e).map_err(invalid)?,
    })
}

impl World {
    /// HP1e-2: the nitric acid location comparison of region `number` with
    /// `method`.
    pub fn compare_nitric_sites(
        &self,
        number: RegionNumber,
        method: NitricMethod,
    ) -> Result<NitricComparison> {
        let shown = self.region(number)?;
        let candidates = shown.industry().site_candidates(shown.region())?;
        let settings = NitricSettings::bundled()?;
        let input = NitricWorksInput {
            method,
            towers: settings.default_towers,
            water_c: settings.default_water_c,
            soda_tower: false,
        };
        let day = day_of(method, input)?;
        let collected = collect_kiln_sources(self, false, &BTreeSet::new())?;
        let coals: Vec<_> = collected
            .fuels
            .iter()
            .filter(|f| {
                f.fuel
                    .is_some_and(|k| collected.kinds[k].kind == KilnFuel::Coal)
            })
            .collect();
        if method == NitricMethod::Retort && coals.is_empty() {
            return Ok(NitricComparison {
                method,
                unestimated: true,
                sites: candidates
                    .iter()
                    .map(|&(id, position)| NitricSite {
                        site: u64::from(id.0),
                        position,
                        estimate: None,
                    })
                    .collect(),
            });
        }

        let mut graph = DeliveryGraph::build(self, number)?;
        let city = IronSource {
            region: number,
            position: graph.shown_city,
            deposit: None,
        };
        // The sources of each material, tagged with its cargo.
        let mut sources: Vec<(IronSource, &'static str)> = Vec::new();
        let mut ranges = BTreeMap::new();
        let mut add = |sources: &mut Vec<(IronSource, &'static str)>,
                       key: &'static str,
                       cargo: &'static str,
                       list: Vec<IronSource>| {
            let start = sources.len();
            sources.extend(list.into_iter().map(|s| (s, cargo)));
            ranges.insert(key, start..sources.len());
        };
        match method {
            NitricMethod::Retort => {
                add(&mut sources, "nitre", "nitre", vec![city.clone()]);
                add(
                    &mut sources,
                    "sulfuric_acid",
                    "sulfuric_acid",
                    acid_sources(self, number, graph.shown_city),
                );
                add(
                    &mut sources,
                    "coal",
                    "coal",
                    coals.iter().map(|c| c.source.clone()).collect(),
                );
            }
            NitricMethod::Oxidation => {
                let mut from = vec![city.clone()];
                for (&n, s) in self.regions() {
                    from.extend(
                        s.industry()
                            .works()
                            .values()
                            .filter(|w| w.kind == WorksKind::AmmoniaWorks)
                            .map(|w| IronSource {
                                region: n,
                                position: w.position,
                                deposit: None,
                            }),
                    );
                }
                add(&mut sources, "liquid_ammonia", "liquid_ammonia", from);
            }
        }
        let tagged: Vec<TaggedSource<'_>> = sources
            .iter()
            .map(|(source, cargo)| TaggedSource { source, cargo })
            .collect();
        let (_, delivered, product_rates) = graph.resolve(self, number, &candidates, &tagged)?;

        // Prices and the works' own daily costs.
        let economy = self.economy();
        let prices = self.merchant_prices(number)?;
        let acid_price = self.quoted_acid_price(number, day.h2so4_kg)?;
        let ammonia_price = match &prices.market {
            Some(book) => {
                book.quote(MerchantChemical::Ammonia, day.ammonia_kg)?
                    .silver_per_kg
            }
            None => {
                ChemicalMarketSettings::bundled()?
                    .ammonia
                    .reference_price_per_kg
            }
        };
        let gauze = match method {
            NitricMethod::Retort => 0,
            NitricMethod::Oxidation => settings.gauze_silver(COMPARED_GRAMS_PER_DAY)?,
        };
        let construction = settings.plant_silver(method, COMPARED_GRAMS_PER_DAY)? + gauze;
        let wages = economy.labor_quote(settings.crew(method, COMPARED_GRAMS_PER_DAY))? as f64;
        let upkeep = WorksSettings::bundled()?.upkeep_per_day(construction)? as f64
            + gauze as f64 / f64::from(settings.gauze_life_days);
        // The coal's own price per kg, for each deposit.
        let mut coal_unit = Vec::new();
        for c in &coals {
            let kind = &collected.kinds[c.fuel.ok_or_else(|| invalid("coal kind"))?];
            let kg = day.coal_heat_j / kind.heat.combustion_j_per_kg;
            coal_unit.push(if kg > 0.0 {
                Some((kg, fuel_unit_cost(self, economy, &c.source, kind, kg)?))
            } else {
                None
            });
        }
        let t = COMPARED_GRAMS_PER_DAY as f64 / 1e6;
        let per_t = 1.0 / t;

        let mut sites = Vec::with_capacity(candidates.len());
        for (ci, &(id, position)) in candidates.iter().enumerate() {
            let rates = &delivered[ci];
            let cheapest = |key: &str| {
                ranges[key]
                    .clone()
                    .filter_map(|i| rates[i].map(|r| (i, r)))
                    .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)))
            };
            let estimate = (|| -> Option<(CostAccumulator, f64)> {
                let mut acc = CostAccumulator::default();
                let mut coal_kg = 0.0;
                match method {
                    NitricMethod::Retort => {
                        let (i, rate) = cheapest("nitre")?;
                        acc.costs.insert(
                            "raw:nitre".into(),
                            day.nitre_kg * prices.nitre_per_kg * per_t,
                        );
                        acc.add_leg("nitre", day.nitre_kg, rate, &sources[i].0, per_t, false);
                        let (i, rate) = cheapest("sulfuric_acid")?;
                        acc.costs.insert(
                            "raw:sulfuric_acid".into(),
                            day.h2so4_kg * acid_price * per_t,
                        );
                        acc.add_leg(
                            "sulfuric_acid",
                            day.h2so4_kg / CHAMBER_ACID_FRACTION,
                            rate,
                            &sources[i].0,
                            per_t,
                            false,
                        );
                        let start = ranges["coal"].start;
                        let (cost, kg, i, rate) = ranges["coal"]
                            .clone()
                            .filter_map(|i| {
                                let (kg, unit) = coal_unit[i - start]?;
                                let rate = rates[i]?;
                                Some((kg * (unit + rate.0), kg, i, rate))
                            })
                            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)))?;
                        coal_kg = kg;
                        acc.costs
                            .insert("fuel:coal".into(), (cost - kg * rate.0) * per_t);
                        acc.add_leg("coal", kg, rate, &sources[i].0, per_t, false);
                    }
                    NitricMethod::Oxidation => {
                        let (i, rate) = cheapest("liquid_ammonia")?;
                        acc.costs
                            .insert("raw:ammonia".into(), day.ammonia_kg * ammonia_price * per_t);
                        acc.add_leg(
                            "liquid_ammonia",
                            day.ammonia_kg,
                            rate,
                            &sources[i].0,
                            per_t,
                            false,
                        );
                    }
                }
                acc.add_leg(
                    "nitric_acid",
                    day.product_kg,
                    product_rates[ci]?,
                    &city,
                    per_t,
                    true,
                );
                acc.costs.insert("wages".into(), wages * per_t);
                acc.costs.insert("upkeep".into(), upkeep * per_t);
                acc.costs
                    .insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
                Some((acc, coal_kg))
            })()
            .and_then(|(acc, coal_kg)| {
                let total: f64 = acc.costs.values().sum();
                total.is_finite().then(|| NitricEstimate {
                    total_cost_per_t: total,
                    costs: acc.costs,
                    design: NitricDesign {
                        grams_per_day: COMPARED_GRAMS_PER_DAY,
                        works: input,
                    },
                    mass_fraction: day.mass_fraction,
                    coal_t_per_t: coal_kg / 1000.0 * per_t,
                    legs: acc.legs,
                })
            });
            sites.push(NitricSite {
                site: u64::from(id.0),
                position,
                estimate,
            });
        }
        sites.sort_by(|a, b| {
            let cost = |s: &NitricSite| {
                s.estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_t)
            };
            cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
        });
        Ok(NitricComparison {
            method,
            unestimated: sites.iter().all(|s| s.estimate.is_none()),
            sites,
        })
    }
}
