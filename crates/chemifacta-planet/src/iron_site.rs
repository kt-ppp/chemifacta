//! MET1d-3 (docs/design/met1d-iron-industry.md decision 3 and the
//! coordinator's answers Q2–Q3; docs/process/MET1d-3.md): the location
//! comparison of ironmaking, 「製鉄（木炭）」 and 「製鉄（コークス）」.
//!
//! For every candidate point of the shown region: the cost of one tonne of
//! pig iron from a blast furnace of the build form's default size (1 t of
//! ore a day), its ore, limestone and fuel brought from the cheapest known
//! source (other regions' included): the source's own facilities (mine,
//! logging camp and kiln, coal mine and ovens) at the furnace's daily needs,
//! the freight by cart road to the candidate (and through the cities on the
//! inter-region routes), the slag's disposal, and the furnace's wages,
//! upkeep and construction over 10 years. Before research the blast is the
//! outside air (cold); after, the hot blast of the screen with its stove.
//!
//! Only what the player measured enters (LOC2's rule): an ore deposit with a
//! surveyed Fe2O3 grade, limestone with a surveyed CaCO3 grade (the rest of
//! both, not measured, as quartz [provisional, simplification]), a wood or
//! coal the player's kilns, ovens or laboratory retort have carbonized (its
//! fuel then as the same tables the kilns and ovens use: the USGS wood at
//! 400 C, the B510 coal at 900 C, with the ash tables).
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::metallurgy::{
    blast_furnace::{self, Operation},
    lot::Lot,
    thermo::{Species, Thermochemistry},
};
use chemifacta_economy::regional::{
    haul::Haul,
    works::{self, DayCost, FurnaceFuel, WorksKind, WorksSettings},
};
use chemifacta_logistics::NodeId;
use chemifacta_world::{DepositId, Position, Property, Region, Substance, SurveyTarget};

use crate::{InterRegionNetwork, PlanetError, RegionNumber, Result, World};

/// The kiln temperature the comparison's charcoal is made at (the kiln's
/// default, coordinator's Q2 b) [provisional].
pub const CHARCOAL_C: u32 = 400;
/// The furnace's daily ore (the build form's default, Q3 b).
pub const ORE_GRAMS_PER_DAY: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IronConditions {
    pub fuel: FurnaceFuel,
    /// Limestone per tonne of ore, kg.
    pub limestone_kg_per_t: u32,
    /// The hot blast after research, C.
    pub hot_blast_c: u32,
}

/// Where an input comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct IronSource {
    pub region: RegionNumber,
    pub position: Position,
    pub deposit: Option<DepositId>,
}

/// One input of a candidate's pig iron: its source, kg per tonne of pig
/// iron, the road and route km and the freight per tonne of pig iron.
#[derive(Debug, Clone, PartialEq)]
pub struct IronLeg {
    /// `ore`, `limestone`, `charcoal` or `coke`.
    pub material: &'static str,
    pub kg_per_t: f64,
    pub km: f64,
    pub cost_per_t: f64,
    pub source: IronSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IronEstimate {
    /// Silver per tonne of pig iron.
    pub total_cost_per_t: f64,
    /// `raw:ore`, `raw:limestone`, `fuel:<fuel>`, `waste:slag`,
    /// `transport:<input>`, `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    pub ore_t_per_t: f64,
    pub fuel_t_per_t: f64,
    pub limestone_t_per_t: f64,
    pub slag_t_per_t: f64,
    pub pig_iron_t_per_day: f64,
    /// The share of the set charge the furnace takes (0.5 while the slag
    /// does not flow, as it runs).
    pub charge_share: f64,
    pub slag_flows: bool,
    pub legs: Vec<IronLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IronSite {
    pub site: NodeId,
    pub position: Position,
    /// None: not estimated (nothing analysed) or no road to any source.
    pub estimate: Option<IronEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IronStage {
    /// The blast, C (before: the region's mean air; counted at 25 C).
    pub blast_c: f64,
    pub stove: bool,
    /// Cheapest first, then by site; the sites without an estimate last.
    pub sites: Vec<IronSite>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IronComparison {
    pub fuel: FurnaceFuel,
    /// No analysed ore or fuel (or limestone, when the charge has some):
    /// 「製鉄の費用は、鉱石と燃料を分析するまで見積もれません。」
    pub unestimated: bool,
    pub before: IronStage,
    pub after: IronStage,
}

/// A fuel as its source makes it.
#[derive(Debug, Clone)]
struct FuelKind {
    key: String,
    /// 1 kg of the fuel.
    lot: Lot,
    rule: FuelRule,
}
#[derive(Debug, Clone, Copy)]
enum FuelRule {
    /// Dry wood cut and carbonized per kg of charcoal.
    Charcoal { wood_per_kg: f64 },
    /// Coal dug (all seams) and charged (the usable seam) per kg of coke.
    Coke {
        dug_per_kg: f64,
        charged_per_kg: f64,
    },
}

#[derive(Debug, Clone)]
struct Source {
    source: IronSource,
    /// The grade (ore, limestone) or the fuel kind's index.
    grade_ppm: u64,
    fuel: Option<usize>,
}

/// One furnace day for a set of compositions (per day; at 1 t of ore).
#[derive(Debug, Clone, Copy)]
struct FurnaceDay {
    ore_kg: f64,
    limestone_kg: f64,
    fuel_kg: f64,
    pig_kg: f64,
    slag_kg: f64,
    share: f64,
    flows: bool,
}

pub(crate) fn invalid(e: impl std::fmt::Display) -> PlanetError {
    PlanetError::Invalid(e.to_string())
}

/// The latest survey of a deposit's `substance` (grade ppm and the point it
/// was taken at).
pub(crate) fn surveyed(
    region: &Region,
    id: DepositId,
    substance: Substance,
) -> Option<(u64, Position)> {
    let target = SurveyTarget::Deposit(id);
    let property = Property::MassFractionPpm(substance);
    let value = region.knowledge().estimate(target, property)?.value;
    if value == 0 {
        return None;
    }
    let at = region
        .knowledge()
        .reports()
        .iter()
        .rev()
        .find(|r| r.target == target && r.measurements.iter().any(|m| m.property == property))?
        .area
        .center;
    Some((value, at))
}

fn day(
    t: &Thermochemistry,
    ore: &Lot,
    flux: Option<&Lot>,
    fuel: &Lot,
    op: &Operation,
    stiff_share: f64,
) -> Result<Option<FurnaceDay>> {
    let e = elements()?;
    // The fuel a heat balance may ask for (far above any day's need).
    let held = fuel.scaled(100_000.0);
    let range = |r: chemifacta_core::metallurgy::Error| match r {
        chemifacta_core::metallurgy::Error::Range(_) => Ok(None),
        other => Err(invalid(other)),
    };
    let plan = |share: f64| {
        blast_furnace::plan(
            t,
            &ore.scaled(share),
            flux.map(|f| f.scaled(share)).as_ref(),
            &held,
            op,
            e,
        )
    };
    let full = match plan(1.0) {
        Ok(Some(p)) => p,
        Ok(None) => return Ok(None),
        Err(r) => return range(r),
    };
    let products = blast_furnace::charge_products(
        t,
        &ore.scaled(full.0),
        flux.map(|f| f.scaled(full.0)).as_ref(),
        &held.scaled(full.1 / 100_000.0),
        e,
    );
    let slag = match products {
        Ok((_, slag)) => slag,
        Err(r) => return range(r),
    };
    let flows = blast_furnace::slag_judgement(&slag, e)
        .map_err(invalid)?
        .flows;
    let (share, fuel_kg) = if flows {
        full
    } else {
        match plan(stiff_share) {
            Ok(Some((s, kg))) => (s * stiff_share, kg),
            Ok(None) => return Ok(None),
            Err(r) => return range(r),
        }
    };
    let smelt = match blast_furnace::smelt(
        t,
        &ore.scaled(share),
        flux.map(|f| f.scaled(share)).as_ref(),
        &fuel.scaled(fuel_kg),
        op,
        e,
    ) {
        Ok(s) => s,
        Err(r) => return range(r),
    };
    let kg = |l: &Lot| l.mass_kg(e).map_err(invalid);
    Ok(Some(FurnaceDay {
        ore_kg: kg(ore)? * share,
        limestone_kg: flux.map_or(Ok(0.0), kg)? * share,
        fuel_kg,
        pig_kg: kg(&smelt.pig_iron)?,
        slag_kg: kg(&smelt.slag)?,
        share,
        flows,
    }))
}

pub(crate) fn elements() -> Result<&'static chemifacta_core::element::ElementTable> {
    static E: std::sync::OnceLock<
        std::result::Result<chemifacta_core::element::ElementTable, String>,
    > = std::sync::OnceLock::new();
    E.get_or_init(|| chemifacta_core::element::ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| PlanetError::Invalid(e.clone()))
}
fn thermo() -> Result<&'static Thermochemistry> {
    static T: std::sync::OnceLock<std::result::Result<Thermochemistry, String>> =
        std::sync::OnceLock::new();
    T.get_or_init(|| Thermochemistry::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| PlanetError::Invalid(e.clone()))
}

pub(crate) fn grams(kg: f64) -> u64 {
    (kg * 1000.0).round().max(1.0) as u64
}

impl World {
    /// MET1d-3: the ironmaking location comparison of region `number`.
    /// `lab_carbonized` holds the woods the player's laboratory retort has
    /// carbonized (`wood:<sample>`).
    pub fn compare_iron_sites(
        &self,
        number: RegionNumber,
        conditions: IronConditions,
        lab_carbonized: &BTreeSet<String>,
    ) -> Result<IronComparison> {
        let settings = WorksSettings::bundled().map_err(invalid)?;
        ensure_conditions(settings, &conditions)?;
        let shown = self.region(number)?;
        let ambient_c = f64::from(
            shown
                .region()
                .truth()
                .climate()
                .mean_temperature_millikelvin,
        ) / 1000.0
            - 273.15;
        let candidates = shown.industry().site_candidates(shown.region())?;
        // What has been carbonized anywhere (the same table is the same
        // fuel).
        let mut carbonized: BTreeSet<String> = lab_carbonized.clone();
        for s in self.regions().values() {
            carbonized.extend(s.industry().carbonized().iter().cloned());
        }
        // The known sources.
        let mut ores = Vec::new();
        let mut limes = Vec::new();
        let mut fuels: Vec<Source> = Vec::new();
        let mut kinds: Vec<FuelKind> = Vec::new();
        for (&n, s) in self.regions() {
            let region = s.region();
            for d in region.truth().deposits() {
                if let Some((ppm, at)) = surveyed(region, d.id, Substance::Fe2O3) {
                    ores.push(Source {
                        source: IronSource {
                            region: n,
                            position: at,
                            deposit: Some(d.id),
                        },
                        grade_ppm: ppm,
                        fuel: None,
                    });
                }
                if let Some((ppm, at)) = surveyed(region, d.id, Substance::CaCO3) {
                    limes.push(Source {
                        source: IronSource {
                            region: n,
                            position: at,
                            deposit: Some(d.id),
                        },
                        grade_ppm: ppm,
                        fuel: None,
                    });
                }
                if conditions.fuel == FurnaceFuel::Coke
                    && let Some((_, at)) = surveyed(region, d.id, Substance::C)
                    && let Some((lot, dug, charged, sample)) =
                        works::coke_estimate(region, d.id).map_err(invalid)?
                    && carbonized.contains(&format!("coal:{sample}"))
                {
                    let key = format!("coke:{n}:{}", d.id.0);
                    kinds.push(FuelKind {
                        key,
                        lot,
                        rule: FuelRule::Coke {
                            dug_per_kg: dug,
                            charged_per_kg: charged,
                        },
                    });
                    fuels.push(Source {
                        source: IronSource {
                            region: n,
                            position: at,
                            deposit: Some(d.id),
                        },
                        grade_ppm: 0,
                        fuel: Some(kinds.len() - 1),
                    });
                }
            }
            if conditions.fuel == FurnaceFuel::Charcoal {
                let sample = region.forest_wood_sample().map_err(invalid)?;
                if carbonized.contains(&format!("wood:{sample}")) {
                    let index = match kinds
                        .iter()
                        .position(|k| k.key == format!("charcoal:{sample}"))
                    {
                        Some(i) => i,
                        None => {
                            let (lot, wood_per_kg) =
                                works::charcoal_estimate(&sample, CHARCOAL_C).map_err(invalid)?;
                            kinds.push(FuelKind {
                                key: format!("charcoal:{sample}"),
                                lot,
                                rule: FuelRule::Charcoal { wood_per_kg },
                            });
                            kinds.len() - 1
                        }
                    };
                    // The forest is represented by the map's grid points
                    // (10 km apart) whose cell has woodland [simplification].
                    let terrain = region.truth().terrain();
                    for z in (0..terrain.side()).step_by(40) {
                        for x in (0..terrain.side()).step_by(40) {
                            let cell = chemifacta_world::Cell { x, z };
                            if region.forest_cell(cell).map_err(invalid)?.woodland_m2 == 0 {
                                continue;
                            }
                            let Some(at) = terrain.position(cell) else {
                                continue;
                            };
                            fuels.push(Source {
                                source: IronSource {
                                    region: n,
                                    position: at,
                                    deposit: None,
                                },
                                grade_ppm: 0,
                                fuel: Some(index),
                            });
                        }
                    }
                }
            }
        }
        let needs_lime = conditions.limestone_kg_per_t > 0;
        let unestimated = ores.is_empty() || fuels.is_empty() || (needs_lime && limes.is_empty());
        let stage = |hot: bool, sites: Vec<IronSite>| IronStage {
            blast_c: if hot {
                f64::from(conditions.hot_blast_c)
            } else {
                ambient_c
            },
            stove: hot,
            sites,
        };
        if unestimated {
            let sites: Vec<IronSite> = candidates
                .iter()
                .map(|(id, p)| IronSite {
                    site: *id,
                    position: *p,
                    estimate: None,
                })
                .collect();
            return Ok(IronComparison {
                fuel: conditions.fuel,
                unestimated: true,
                before: stage(false, sites.clone()),
                after: stage(true, sites),
            });
        }
        // Freight: each source's region to its city, the cities between
        // regions, and the shown region's road from every candidate.
        let mut roads: BTreeMap<RegionNumber, Haul> = BTreeMap::new();
        for (&n, s) in self.regions() {
            roads.insert(n, s.industry().haul(s.region())?);
        }
        let all: Vec<&Source> = ores.iter().chain(&limes).chain(&fuels).collect();
        // Silver per kg and km from a source to its region's city.
        let mut to_city: Vec<Option<(f64, f64)>> = Vec::with_capacity(all.len());
        for src in &all {
            let n = src.source.region;
            if n == number {
                to_city.push(Some((0.0, 0.0)));
                continue;
            }
            let road = roads
                .get_mut(&n)
                .ok_or(PlanetError::Missing("region road"))?;
            let city = road.city;
            let region = self.region(n)?.region();
            to_city.push(road.rates_from(region, src.source.position, &[city])?[0]);
        }
        let catalog = shown.industry().logistics().catalog();
        let mut between: BTreeMap<RegionNumber, Option<(f64, f64)>> = BTreeMap::new();
        for &n in self.regions().keys() {
            if n == number {
                continue;
            }
            between.insert(
                n,
                InterRegionNetwork::bulk_freight(self.config(), catalog, n, number)
                    .ok()
                    .map(|f| (f.freight_per_kg, f.distance_km as f64)),
            );
        }
        // The furnace days of each composition and stage.
        let t = thermo()?;
        let e = elements()?;
        let stiff = settings.furnace.stiff_slag_charge_share;
        let ore_lot = |ppm: u64| {
            works::surveyed_lot(
                works::ORE_MATERIAL,
                Species::Hematite,
                ppm,
                ORE_GRAMS_PER_DAY as f64 / 1000.0,
            )
        };
        let lime_lot = |ppm: u64| {
            works::surveyed_lot(
                works::LIMESTONE_MATERIAL,
                Species::Calcite,
                ppm,
                f64::from(conditions.limestone_kg_per_t) * ORE_GRAMS_PER_DAY as f64 / 1e6,
            )
        };
        let ore_grades: BTreeSet<u64> = ores.iter().map(|s| s.grade_ppm).collect();
        let lime_grades: BTreeSet<Option<u64>> = if needs_lime {
            limes.iter().map(|s| Some(s.grade_ppm)).collect()
        } else {
            BTreeSet::from([None])
        };
        let mut days: BTreeMap<(bool, u64, Option<u64>, usize), Option<FurnaceDay>> =
            BTreeMap::new();
        for hot in [false, true] {
            let blast_k = if hot {
                f64::from(conditions.hot_blast_c) + 273.15
            } else {
                298.15
            };
            for &og in &ore_grades {
                let ore = ore_lot(og).map_err(invalid)?;
                for &lg in &lime_grades {
                    let flux = lg.map(lime_lot).transpose().map_err(invalid)?;
                    let make = match blast_furnace::pig_iron_kg(t, &ore, flux.as_ref(), e) {
                        Ok(kg) => kg / 1000.0,
                        Err(_) => continue,
                    };
                    let op = Operation {
                        blast_k,
                        stove: hot,
                        scale: blast_furnace::scale(t, make).map_err(invalid)?,
                    };
                    for (fi, kind) in kinds.iter().enumerate() {
                        let d = day(t, &ore, flux.as_ref(), &kind.lot, &op, stiff)?;
                        days.insert((hot, og, lg, fi), d);
                    }
                }
            }
        }
        // Source costs per kg at each day's needs (memoized by source).
        let economy = self.economy();
        let slag_price = works::slag_price_per_kg().map_err(invalid)?;
        let furnace_cost = |hot: bool| -> Result<DayCost> {
            works::works_day_cost(economy, WorksKind::BlastFurnace, ORE_GRAMS_PER_DAY, hot)
                .map_err(invalid)
        };
        let furnace = [furnace_cost(false)?, furnace_cost(true)?];
        let mine_cost = |src: &Source, kg: f64| -> Result<f64> {
            let s = self.region(src.source.region)?;
            let deposit = src.source.deposit.ok_or(PlanetError::Missing("deposit"))?;
            Ok(s.industry()
                .mine_day_cost(s.region(), economy, deposit, grams(kg))
                .map_err(invalid)?
                .total()
                / kg)
        };
        let fuel_cost = |src: &Source, kind: &FuelKind, kg: f64| -> Result<f64> {
            Ok(match kind.rule {
                FuelRule::Charcoal { wood_per_kg } => {
                    let wood = grams(kg * wood_per_kg);
                    (works::works_day_cost(economy, WorksKind::LoggingCamp, wood, false)
                        .map_err(invalid)?
                        .total()
                        + works::works_day_cost(economy, WorksKind::CharcoalKiln, wood, false)
                            .map_err(invalid)?
                            .total())
                        / kg
                }
                FuelRule::Coke {
                    dug_per_kg,
                    charged_per_kg,
                } => {
                    let s = self.region(src.source.region)?;
                    let deposit = src.source.deposit.ok_or(PlanetError::Missing("deposit"))?;
                    (s.industry()
                        .mine_day_cost(s.region(), economy, deposit, grams(kg * dug_per_kg))
                        .map_err(invalid)?
                        .total()
                        + works::works_day_cost(
                            economy,
                            WorksKind::CokeOvens,
                            grams(kg * charged_per_kg),
                            false,
                        )
                        .map_err(invalid)?
                        .total())
                        / kg
                }
            })
        };
        // The shown region's road from every candidate to every source (and
        // its city, for the other regions' sources).
        let shown_road = roads
            .get_mut(&number)
            .ok_or(PlanetError::Missing("region road"))?;
        let city = shown_road.city;
        let mut points: Vec<Position> = all
            .iter()
            .map(|s| {
                if s.source.region == number {
                    s.source.position
                } else {
                    city
                }
            })
            .collect();
        points.push(city);
        let mut sites_of = [Vec::new(), Vec::new()];
        for &(id, at) in &candidates {
            let rates = shown_road.rates_from(shown.region(), at, &points)?;
            // Silver per kg and km from each source to the candidate.
            let delivered: Vec<Option<(f64, f64)>> = all
                .iter()
                .enumerate()
                .map(|(i, src)| {
                    let here = rates[i]?;
                    if src.source.region == number {
                        return Some(here);
                    }
                    let (c1, k1) = to_city[i]?;
                    let (c2, k2) = between.get(&src.source.region).copied().flatten()?;
                    Some((c1 + c2 + here.0, k1 + k2 + here.1))
                })
                .collect();
            for (si, hot) in [false, true].into_iter().enumerate() {
                let mut best: Option<IronEstimate> = None;
                for (oi, ore) in ores.iter().enumerate() {
                    let Some(ore_rate) = delivered[oi] else {
                        continue;
                    };
                    let lime_options: Vec<Option<usize>> = if needs_lime {
                        (0..limes.len()).map(Some).collect()
                    } else {
                        vec![None]
                    };
                    for li in lime_options {
                        let lime_rate = match li {
                            Some(l) => match delivered[ores.len() + l] {
                                Some(r) => Some(r),
                                None => continue,
                            },
                            None => None,
                        };
                        for (fi, fuel) in fuels.iter().enumerate() {
                            let Some(fuel_rate) = delivered[ores.len() + limes.len() + fi] else {
                                continue;
                            };
                            let kind_index = fuel.fuel.ok_or(PlanetError::Missing("fuel kind"))?;
                            let lg = li.map(|l| limes[l].grade_ppm);
                            let Some(Some(d)) = days.get(&(hot, ore.grade_ppm, lg, kind_index))
                            else {
                                continue;
                            };
                            if d.pig_kg <= 0.0 {
                                continue;
                            }
                            let per_t = 1000.0 / d.pig_kg;
                            let kind = &kinds[kind_index];
                            let mut c: BTreeMap<String, f64> = BTreeMap::new();
                            let mut legs = Vec::new();
                            c.insert(
                                "raw:ore".into(),
                                d.ore_kg * mine_cost(ore, d.ore_kg)? * per_t,
                            );
                            c.insert("transport:ore".into(), d.ore_kg * ore_rate.0 * per_t);
                            legs.push(IronLeg {
                                material: "ore",
                                kg_per_t: d.ore_kg * per_t,
                                km: ore_rate.1,
                                cost_per_t: d.ore_kg * ore_rate.0 * per_t,
                                source: ore.source.clone(),
                            });
                            if let (Some(l), Some(rate)) = (li, lime_rate) {
                                let lime = &limes[l];
                                c.insert(
                                    "raw:limestone".into(),
                                    d.limestone_kg * mine_cost(lime, d.limestone_kg)? * per_t,
                                );
                                c.insert(
                                    "transport:limestone".into(),
                                    d.limestone_kg * rate.0 * per_t,
                                );
                                legs.push(IronLeg {
                                    material: "limestone",
                                    kg_per_t: d.limestone_kg * per_t,
                                    km: rate.1,
                                    cost_per_t: d.limestone_kg * rate.0 * per_t,
                                    source: lime.source.clone(),
                                });
                            }
                            let fuel_name = conditions.fuel.code();
                            c.insert(
                                format!("fuel:{fuel_name}"),
                                d.fuel_kg * fuel_cost(fuel, kind, d.fuel_kg)? * per_t,
                            );
                            c.insert(
                                format!("transport:{fuel_name}"),
                                d.fuel_kg * fuel_rate.0 * per_t,
                            );
                            legs.push(IronLeg {
                                material: fuel_name,
                                kg_per_t: d.fuel_kg * per_t,
                                km: fuel_rate.1,
                                cost_per_t: d.fuel_kg * fuel_rate.0 * per_t,
                                source: fuel.source.clone(),
                            });
                            c.insert("waste:slag".into(), d.slag_kg * slag_price * per_t);
                            let f = furnace[si];
                            c.insert("wages".into(), f.wages * per_t);
                            c.insert("upkeep".into(), f.upkeep * per_t);
                            c.insert("capital".into(), f.capital * per_t);
                            let total: f64 = c.values().sum();
                            if !total.is_finite() {
                                continue;
                            }
                            if best.as_ref().is_none_or(|b| total < b.total_cost_per_t) {
                                best = Some(IronEstimate {
                                    total_cost_per_t: total,
                                    costs: c,
                                    ore_t_per_t: d.ore_kg * per_t / 1000.0,
                                    fuel_t_per_t: d.fuel_kg * per_t / 1000.0,
                                    limestone_t_per_t: d.limestone_kg * per_t / 1000.0,
                                    slag_t_per_t: d.slag_kg * per_t / 1000.0,
                                    pig_iron_t_per_day: d.pig_kg / 1000.0,
                                    charge_share: d.share,
                                    slag_flows: d.flows,
                                    legs,
                                });
                            }
                        }
                    }
                }
                sites_of[si].push(IronSite {
                    site: id,
                    position: at,
                    estimate: best,
                });
            }
        }
        let [before, after] = sites_of.map(|mut sites| {
            sites.sort_by(|a, b| {
                let ca = a
                    .estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_t);
                let cb = b
                    .estimate
                    .as_ref()
                    .map_or(f64::INFINITY, |e| e.total_cost_per_t);
                ca.total_cmp(&cb).then(a.site.cmp(&b.site))
            });
            sites
        });
        Ok(IronComparison {
            fuel: conditions.fuel,
            unestimated: false,
            before: stage(false, before),
            after: stage(true, after),
        })
    }
}

fn ensure_conditions(settings: &WorksSettings, c: &IronConditions) -> Result<()> {
    if c.limestone_kg_per_t > settings.furnace.max_limestone_kg_per_t
        || !settings.hot_blast_ok(c.hot_blast_c).map_err(invalid)?
    {
        return Err(PlanetError::Invalid("iron comparison conditions".into()));
    }
    Ok(())
}
