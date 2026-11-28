//! CER1d (docs/design/cer1-ceramics.md CER1d decision 3; docs/process/
//! CER1d.md): the location comparison of the glassworks (「ガラス」) and the
//! lime kiln (「石灰」).
//!
//! For every candidate point of the shown region: the cost of one tonne of
//! glass (or quicklime) from a works of the build form's default size, its
//! inputs brought from the cheapest known source (other regions' included,
//! as MET1d-3's ironmaking): the washed sand of a river-sand pit, limestone,
//! the region's soda ash (its soda factories, or the city), and the fuel
//! (coal of a coal deposit, wood of a forest, charcoal of a carbonized
//! wood: the cheapest of all), the product hauled to the shown region's city,
//! and the works' wages, upkeep and construction over 10 years. Before
//! research the glassworks melts in the crucible furnace, after it in the
//! regenerative furnace (its retrofit in the construction); the lime kiln is
//! the same kiln in both.
//!
//! Only what the player measured enters (LOC2's rule): a sand deposit with a
//! surveyed SiO2 grade, limestone with a surveyed CaCO3 grade (the rest of
//! both, not measured, as quartz [provisional, simplification]), a coal
//! deposit with a surveyed C grade (burned as the deposit's coal), a forest's
//! wood (its USGS analysis), a charcoal whose wood was carbonized. Soda ash
//! is valued at the city market's reference price (what the player's own
//! soda ash would sell for) [provisional].
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    glass::{self, model::MeltState},
    kiln::{self, GlassFurnace},
    metallurgy::{lot::Lot, thermo::Species},
};
use chemifacta_economy::regional::{
    FactoryProduct,
    haul::Haul,
    mine::MineSettings,
    works::{self, DayCost, KilnFuel, WorksKind},
};
use chemifacta_logistics::NodeId;
use chemifacta_world::{Mineral, Position, Property, Region, Substance, SurveyTarget};

use crate::{InterRegionNetwork, IronSource, PlanetError, RegionNumber, Result, World};

/// The glassworks' default batch a day (the build form's), g.
pub const GLASS_BATCH_GRAMS_PER_DAY: u64 = 500_000;
/// The lime kiln's default limestone a day (the build form's), g.
pub const LIME_STONE_GRAMS_PER_DAY: u64 = 4_000_000;
/// The build form's default batch per tonne (CER1a 6.1's pure batch without
/// cullet, rounded), kg.
pub const DEFAULT_SAND_KG_PER_T: u32 = 620;
pub const DEFAULT_SODA_ASH_KG_PER_T: u32 = 190;
pub const DEFAULT_LIMESTONE_KG_PER_T: u32 = 190;
/// The charcoal of the comparison (the kiln's default) [provisional].
const CHARCOAL_C: u32 = 400;

/// What the works makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KilnProduct {
    Glass,
    Lime,
}

impl KilnProduct {
    pub fn code(self) -> &'static str {
        match self {
            Self::Glass => "glass",
            Self::Lime => "lime",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "glass" => Some(Self::Glass),
            "lime" => Some(Self::Lime),
            _ => None,
        }
    }
}

/// One input (or the product) of a candidate: per tonne of product.
#[derive(Debug, Clone, PartialEq)]
pub struct KilnLeg {
    /// `sand`, `limestone`, `soda_ash`, `coal`, `wood`, `charcoal`, or the
    /// product `glass` / `quicklime` (to the city).
    pub material: &'static str,
    pub kg_per_t: f64,
    pub km: f64,
    pub cost_per_t: f64,
    pub source: IronSource,
    pub outgoing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KilnEstimate {
    /// Silver per tonne of product.
    pub total_cost_per_t: f64,
    /// `raw:<input>`, `fuel:<fuel>`, `transport:<input or product>`,
    /// `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    pub fuel: KilnFuel,
    pub fuel_t_per_t: f64,
    pub product_t_per_day: f64,
    pub legs: Vec<KilnLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KilnSite {
    pub site: NodeId,
    pub position: Position,
    pub estimate: Option<KilnEstimate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KilnStage {
    /// The glassworks' furnace (the lime kiln: None).
    pub furnace: Option<GlassFurnace>,
    /// Cheapest first, then by site; the sites without an estimate last.
    pub sites: Vec<KilnSite>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KilnComparison {
    pub product: KilnProduct,
    /// No analysed sand (glass) or limestone, or no fuel: every site 「？」.
    pub unestimated: bool,
    pub before: KilnStage,
    pub after: KilnStage,
}

#[derive(Debug, Clone)]
pub(crate) struct Source {
    pub(crate) source: IronSource,
    pub(crate) grade_ppm: u64,
    /// The fuel kind's index (fuels only).
    pub(crate) fuel: Option<usize>,
}

#[derive(Debug, Clone)]
pub(crate) struct FuelKind {
    pub(crate) kind: KilnFuel,
    /// 1 kg of the fuel and its heat.
    pub(crate) heat: kiln::Fuel,
    /// Charcoal: dry wood cut and carbonized per kg.
    pub(crate) wood_per_kg: f64,
}

/// One works day for a set of compositions.
#[derive(Debug, Clone, Copy)]
struct Day {
    sand_kg: f64,
    soda_kg: f64,
    limestone_kg: f64,
    fuel_kg: f64,
    product_kg: f64,
}

pub(crate) fn invalid(e: impl std::fmt::Display) -> PlanetError {
    PlanetError::Invalid(e.to_string())
}

pub(crate) fn elements() -> Result<&'static chemifacta_core::element::ElementTable> {
    static E: std::sync::OnceLock<
        std::result::Result<chemifacta_core::element::ElementTable, String>,
    > = std::sync::OnceLock::new();
    E.get_or_init(|| chemifacta_core::element::ElementTable::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| PlanetError::Invalid(e.clone()))
}

pub(crate) fn surveyed(
    region: &Region,
    id: chemifacta_world::DepositId,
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

pub(crate) fn grams(kg: f64) -> u64 {
    (kg * 1000.0).round().max(1.0) as u64
}

pub(crate) struct CollectedSources {
    pub(crate) sands: Vec<Source>,
    pub(crate) limes: Vec<Source>,
    pub(crate) fuels: Vec<Source>,
    pub(crate) kinds: Vec<FuelKind>,
}

pub(crate) fn collect_kiln_sources(
    world: &World,
    include_sand_and_lime: bool,
    carbonized: &BTreeSet<String>,
) -> Result<CollectedSources> {
    let e = elements()?;
    let mut sands = Vec::new();
    let mut limes = Vec::new();
    let mut fuels: Vec<Source> = Vec::new();
    let mut kinds: Vec<FuelKind> = Vec::new();
    for (&n, s) in world.regions() {
        let region = s.region();
        for d in region.truth().deposits() {
            let at = |p: Position| IronSource {
                region: n,
                position: p,
                deposit: Some(d.id),
            };
            if include_sand_and_lime
                && d.mineral == Mineral::RiverSand
                && let Some((ppm, p)) = surveyed(region, d.id, Substance::SiO2)
            {
                sands.push(Source {
                    source: at(p),
                    grade_ppm: ppm,
                    fuel: None,
                });
            }
            if include_sand_and_lime
                && d.mineral == Mineral::Limestone
                && let Some((ppm, p)) = surveyed(region, d.id, Substance::CaCO3)
            {
                limes.push(Source {
                    source: at(p),
                    grade_ppm: ppm,
                    fuel: None,
                });
            }
            if d.mineral == Mineral::Coal
                && let Some((_, p)) = surveyed(region, d.id, Substance::C)
                && let Some(a) = region.coal_analysis(d.id, e).map_err(invalid)?
            {
                let ash = region.coal_ash(d.id, e).map_err(invalid)?;
                let reported = a.carbon + a.hydrogen + a.oxygen + a.nitrogen + a.sulfur + a.ash;
                let lot = chemifacta_world::coal_lot(&a, ash.as_ref(), 1.0 / reported, e)
                    .map_err(invalid)?;
                let heat = kiln::fuel(&lot, e).map_err(invalid)?;
                kinds.push(FuelKind {
                    kind: KilnFuel::Coal,
                    heat,
                    wood_per_kg: 0.0,
                });
                fuels.push(Source {
                    source: at(p),
                    grade_ppm: 0,
                    fuel: Some(kinds.len() - 1),
                });
            }
        }
        // Wood and (carbonized) charcoal of the region's forest, at the
        // map's grid points with woodland [simplification].
        let sample = region.forest_wood_sample().map_err(invalid)?;
        let analysis = chemifacta_world::wood_analysis(&sample).map_err(invalid)?;
        let wood_lot = Lot::wood(&analysis, 1.0, e).map_err(invalid)?;
        let mut forest_kinds = vec![kinds.len()];
        kinds.push(FuelKind {
            kind: KilnFuel::Wood,
            heat: kiln::fuel(&wood_lot, e).map_err(invalid)?,
            wood_per_kg: 1.0,
        });
        if carbonized.contains(&format!("wood:{sample}")) {
            let (lot, wood_per_kg) =
                works::charcoal_estimate(&sample, CHARCOAL_C).map_err(invalid)?;
            forest_kinds.push(kinds.len());
            kinds.push(FuelKind {
                kind: KilnFuel::Charcoal,
                heat: kiln::fuel(&lot, e).map_err(invalid)?,
                wood_per_kg,
            });
        }
        let terrain = region.truth().terrain();
        for z in (0..terrain.side()).step_by(40) {
            for x in (0..terrain.side()).step_by(40) {
                let cell = chemifacta_world::Cell { x, z };
                if region.forest_cell(cell).map_err(invalid)?.woodland_m2 == 0 {
                    continue;
                }
                let Some(p) = terrain.position(cell) else {
                    continue;
                };
                for &k in &forest_kinds {
                    fuels.push(Source {
                        source: IronSource {
                            region: n,
                            position: p,
                            deposit: None,
                        },
                        grade_ppm: 0,
                        fuel: Some(k),
                    });
                }
            }
        }
    }
    Ok(CollectedSources {
        sands,
        limes,
        fuels,
        kinds,
    })
}

pub(crate) fn mine_unit_cost(
    world: &World,
    economy: &chemifacta_economy::Economy,
    src: &IronSource,
    kg: f64,
) -> Result<f64> {
    let s = world.region(src.region)?;
    let deposit = src.deposit.ok_or(PlanetError::Missing("deposit"))?;
    Ok(s.industry()
        .mine_day_cost(s.region(), economy, deposit, grams(kg))
        .map_err(invalid)?
        .total()
        / kg)
}

pub(crate) fn fuel_unit_cost(
    world: &World,
    economy: &chemifacta_economy::Economy,
    src: &IronSource,
    kind: &FuelKind,
    kg: f64,
) -> Result<f64> {
    Ok(match kind.kind {
        KilnFuel::Coal => mine_unit_cost(world, economy, src, kg)?,
        KilnFuel::Wood => {
            works::works_day_cost(economy, WorksKind::LoggingCamp, grams(kg), false)
                .map_err(invalid)?
                .total()
                / kg
        }
        KilnFuel::Charcoal => {
            let wood = grams(kg * kind.wood_per_kg);
            (works::works_day_cost(economy, WorksKind::LoggingCamp, wood, false)
                .map_err(invalid)?
                .total()
                + works::works_day_cost(economy, WorksKind::CharcoalKiln, wood, false)
                    .map_err(invalid)?
                    .total())
                / kg
        }
    })
}

/// The day of a glassworks melting the default batch of these grades with
/// this fuel (None when the batch does not melt or the model refuses it).
fn glass_day(
    sand_ppm: u64,
    lime_ppm: Option<u64>,
    fuel: &kiln::Fuel,
    furnace: GlassFurnace,
) -> Result<Option<Day>> {
    let e = elements()?;
    let rated = GLASS_BATCH_GRAMS_PER_DAY as f64 / 1000.0;
    let sum =
        f64::from(DEFAULT_SAND_KG_PER_T + DEFAULT_SODA_ASH_KG_PER_T + DEFAULT_LIMESTONE_KG_PER_T);
    let part = |kg_per_t: u32| rated * f64::from(kg_per_t) / sum;
    let sand = works::surveyed_lot(
        works::SAND_MATERIAL,
        Species::Quartz,
        sand_ppm,
        part(DEFAULT_SAND_KG_PER_T),
    )
    .map_err(invalid)?;
    let soda =
        glass::lots::soda_ash(part(DEFAULT_SODA_ASH_KG_PER_T), "estimate", e).map_err(invalid)?;
    let mut batch = glass::lots::add_to_batch(None, sand).map_err(invalid)?;
    batch = glass::lots::add_to_batch(Some(batch), soda).map_err(invalid)?;
    let limestone_kg = match lime_ppm {
        Some(ppm) => {
            let l = works::surveyed_lot(
                works::LIMESTONE_MATERIAL,
                Species::Calcite,
                ppm,
                part(DEFAULT_LIMESTONE_KG_PER_T),
            )
            .map_err(invalid)?;
            batch = glass::lots::add_to_batch(Some(batch), l).map_err(invalid)?;
            part(DEFAULT_LIMESTONE_KG_PER_T)
        }
        None => 0.0,
    };
    let (melt, heat) = match kiln::glass_day(&batch, furnace, rated / 1000.0, fuel, e) {
        Ok(x) => x,
        Err(
            chemifacta_core::metallurgy::Error::Range(_)
            | chemifacta_core::metallurgy::Error::Input(_),
        ) => {
            return Ok(None);
        }
        Err(other) => return Err(invalid(other)),
    };
    if !melt
        .product
        .glass
        .as_ref()
        .is_some_and(|g| g.melt.state == MeltState::Melted)
    {
        return Ok(None);
    }
    Ok(Some(Day {
        sand_kg: part(DEFAULT_SAND_KG_PER_T),
        soda_kg: part(DEFAULT_SODA_ASH_KG_PER_T),
        limestone_kg,
        fuel_kg: heat.fuel_kg,
        product_kg: melt.product.mass_kg(e).map_err(invalid)?,
    }))
}

/// The day of a lime kiln burning the default limestone of this grade.
fn lime_day(lime_ppm: u64, fuel: &kiln::Fuel) -> Result<Option<Day>> {
    let e = elements()?;
    let rated = LIME_STONE_GRAMS_PER_DAY as f64 / 1000.0;
    let stone = works::surveyed_lot(works::LIMESTONE_MATERIAL, Species::Calcite, lime_ppm, rated)
        .map_err(invalid)?;
    let (burnt, heat) = match kiln::lime_day(&stone, rated / 1000.0, fuel) {
        Ok(x) => x,
        Err(
            chemifacta_core::metallurgy::Error::Range(_)
            | chemifacta_core::metallurgy::Error::Input(_),
        ) => {
            return Ok(None);
        }
        Err(other) => return Err(invalid(other)),
    };
    Ok(Some(Day {
        sand_kg: 0.0,
        soda_kg: 0.0,
        limestone_kg: rated,
        fuel_kg: heat.fuel_kg,
        product_kg: burnt.product.mass_kg(e).map_err(invalid)?,
    }))
}

impl World {
    /// CER1d: the glassworks' or lime kiln's location comparison of region
    /// `number`. `lab_carbonized` holds the woods the player's laboratory
    /// retort has carbonized (`wood:<sample>`).
    pub fn compare_kiln_sites(
        &self,
        number: RegionNumber,
        product: KilnProduct,
        lab_carbonized: &BTreeSet<String>,
    ) -> Result<KilnComparison> {
        let shown = self.region(number)?;
        let candidates = shown.industry().site_candidates(shown.region())?;
        let mut carbonized: BTreeSet<String> = lab_carbonized.clone();
        for s in self.regions().values() {
            carbonized.extend(s.industry().carbonized().iter().cloned());
        }
        let glass = product == KilnProduct::Glass;
        // The known sources.
        let collected = collect_kiln_sources(self, true, &carbonized)?;
        let sands = if glass { collected.sands } else { Vec::new() };
        let limes = collected.limes;
        let fuels = collected.fuels;
        let kinds = collected.kinds;
        // The shown region's soda ash: its soda factories and its city.
        let city_position = shown.industry().warehouse_position(shown.region())?;
        let mut sodas = vec![IronSource {
            region: number,
            position: city_position,
            deposit: None,
        }];
        if glass {
            for f in shown.industry().factories().values() {
                if f.product() == FactoryProduct::SodaAsh {
                    sodas.push(IronSource {
                        region: number,
                        position: f.position,
                        deposit: None,
                    });
                }
            }
        }
        let soda_price = chemifacta_economy::EconomyConfig::bundled()
            .map_err(invalid)?
            .market_prices
            .iter()
            .find(|p| p.component == "Na2CO3")
            .map(|p| p.silver_per_kg)
            .ok_or(PlanetError::Missing("soda-ash price"))?;
        let unestimated = fuels.is_empty() || limes.is_empty() || (glass && sands.is_empty());
        let stage_furnaces = if glass {
            [
                Some(GlassFurnace::Crucible),
                Some(GlassFurnace::Regenerative),
            ]
        } else {
            [None, None]
        };
        if unestimated {
            let sites: Vec<KilnSite> = candidates
                .iter()
                .map(|(id, p)| KilnSite {
                    site: *id,
                    position: *p,
                    estimate: None,
                })
                .collect();
            return Ok(KilnComparison {
                product,
                unestimated: true,
                before: KilnStage {
                    furnace: stage_furnaces[0],
                    sites: sites.clone(),
                },
                after: KilnStage {
                    furnace: stage_furnaces[1],
                    sites,
                },
            });
        }
        // Freight: each source's region to its city, the cities between
        // regions, and the shown region's road from every candidate.
        let mut roads: BTreeMap<RegionNumber, Haul> = BTreeMap::new();
        for (&n, s) in self.regions() {
            roads.insert(n, s.industry().haul(s.region())?);
        }
        let all: Vec<IronSource> = sands
            .iter()
            .chain(&limes)
            .chain(&fuels)
            .map(|s| s.source.clone())
            .chain(sodas.iter().cloned())
            .collect();
        let mut to_city: Vec<Option<(f64, f64)>> = Vec::with_capacity(all.len());
        for src in &all {
            let n = src.region;
            if n == number {
                to_city.push(Some((0.0, 0.0)));
                continue;
            }
            let road = roads
                .get_mut(&n)
                .ok_or(PlanetError::Missing("region road"))?;
            let city = road.city;
            let region = self.region(n)?.region();
            to_city.push(road.rates_from(region, src.position, &[city])?[0]);
        }
        let catalog = shown.industry().logistics().catalog();
        let mut between: BTreeMap<RegionNumber, Option<(f64, f64)>> = BTreeMap::new();
        for &n in self.regions().keys() {
            if n != number {
                between.insert(
                    n,
                    InterRegionNetwork::bulk_freight(self.config(), catalog, n, number)
                        .ok()
                        .map(|f| (f.freight_per_kg, f.distance_km as f64)),
                );
            }
        }
        // The works' days of each composition, fuel kind and stage.
        let sand_grades: BTreeSet<u64> = sands.iter().map(|s| s.grade_ppm).collect();
        let lime_grades: BTreeSet<u64> = limes.iter().map(|s| s.grade_ppm).collect();
        let mut days: BTreeMap<(usize, u64, u64, usize), Option<Day>> = BTreeMap::new();
        for (si, furnace) in stage_furnaces.iter().enumerate() {
            for (ki, kind) in kinds.iter().enumerate() {
                for &lg in &lime_grades {
                    if glass {
                        for &sg in &sand_grades {
                            let furnace = furnace.ok_or(PlanetError::Missing("furnace"))?;
                            days.insert(
                                (si, sg, lg, ki),
                                glass_day(sg, Some(lg), &kind.heat, furnace)?,
                            );
                        }
                    } else {
                        days.insert((si, 0, lg, ki), lime_day(lg, &kind.heat)?);
                    }
                }
            }
        }
        // Source costs per kg at each day's needs.
        let economy = self.economy();
        let works_kind = if glass {
            WorksKind::Glassworks
        } else {
            WorksKind::LimeKiln
        };
        let rated_grams = if glass {
            GLASS_BATCH_GRAMS_PER_DAY
        } else {
            LIME_STONE_GRAMS_PER_DAY
        };
        let works_cost = |after: bool| -> Result<DayCost> {
            works::works_day_cost(economy, works_kind, rated_grams, after && glass).map_err(invalid)
        };
        let stage_costs = [works_cost(false)?, works_cost(true)?];
        let recovery = MineSettings::bundled()
            .map_err(invalid)?
            .washing
            .sand_quartz_recovery;
        let mine_cost = |src: &IronSource, kg: f64| mine_unit_cost(self, economy, src, kg);
        let fuel_cost = |src: &IronSource, kind: &FuelKind, kg: f64| {
            fuel_unit_cost(self, economy, src, kind, kg)
        };
        let shown_road = roads
            .get_mut(&number)
            .ok_or(PlanetError::Missing("region road"))?;
        let city = shown_road.city;
        let mut points: Vec<Position> = all
            .iter()
            .map(|s| if s.region == number { s.position } else { city })
            .collect();
        points.push(city);
        let product_item = if glass { "glass" } else { "quicklime" };
        let city_source = IronSource {
            region: number,
            position: city,
            deposit: None,
        };
        let (n_sand, n_lime, n_fuel) = (sands.len(), limes.len(), fuels.len());
        let mut sites_of = [Vec::new(), Vec::new()];
        for &(id, at) in &candidates {
            let rates = shown_road.rates_from(shown.region(), at, &points)?;
            let delivered: Vec<Option<(f64, f64)>> = all
                .iter()
                .enumerate()
                .map(|(i, src)| {
                    let here = rates[i]?;
                    if src.region == number {
                        return Some(here);
                    }
                    let (c1, k1) = to_city[i]?;
                    let (c2, k2) = between.get(&src.region).copied().flatten()?;
                    Some((c1 + c2 + here.0, k1 + k2 + here.1))
                })
                .collect();
            let product_rate = rates[all.len()];
            // The cheapest soda ash source.
            let soda = (0..sodas.len())
                .filter_map(|i| delivered[n_sand + n_lime + n_fuel + i].map(|r| (i, r)))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(&b.0)));
            for (si, stage_cost) in stage_costs.iter().enumerate() {
                let mut best: Option<KilnEstimate> = None;
                let sand_options: Vec<Option<usize>> = if glass {
                    (0..n_sand).map(Some).collect()
                } else {
                    vec![None]
                };
                for sand_i in sand_options {
                    let sand_rate = match sand_i {
                        Some(i) => match delivered[i] {
                            Some(r) => Some(r),
                            None => continue,
                        },
                        None => None,
                    };
                    for li in 0..n_lime {
                        let Some(lime_rate) = delivered[n_sand + li] else {
                            continue;
                        };
                        for fi in 0..n_fuel {
                            let Some(fuel_rate) = delivered[n_sand + n_lime + fi] else {
                                continue;
                            };
                            let fuel = &fuels[fi];
                            let ki = fuel.fuel.ok_or(PlanetError::Missing("fuel kind"))?;
                            let sg = sand_i.map_or(0, |i| sands[i].grade_ppm);
                            let Some(Some(d)) = days.get(&(si, sg, limes[li].grade_ppm, ki)) else {
                                continue;
                            };
                            if d.product_kg <= 0.0 {
                                continue;
                            }
                            let per_t = 1000.0 / d.product_kg;
                            let kind = &kinds[ki];
                            let mut c: BTreeMap<String, f64> = BTreeMap::new();
                            let mut legs = Vec::new();
                            let mut leg =
                                |c: &mut BTreeMap<String, f64>,
                                 material: &'static str,
                                 kg: f64,
                                 rate: (f64, f64),
                                 source: &IronSource,
                                 outgoing: bool| {
                                    c.insert(format!("transport:{material}"), kg * rate.0 * per_t);
                                    legs.push(KilnLeg {
                                        material,
                                        kg_per_t: kg * per_t,
                                        km: rate.1,
                                        cost_per_t: kg * rate.0 * per_t,
                                        source: source.clone(),
                                        outgoing,
                                    });
                                };
                            if let (Some(i), Some(rate)) = (sand_i, sand_rate) {
                                // The pit digs the sand the washing keeps.
                                let dug = d.sand_kg / recovery;
                                c.insert(
                                    "raw:sand".into(),
                                    dug * mine_cost(&sands[i].source, dug)? * per_t,
                                );
                                leg(&mut c, "sand", d.sand_kg, rate, &sands[i].source, false);
                            }
                            if d.soda_kg > 0.0 {
                                let Some((soda_i, rate)) = soda else {
                                    continue;
                                };
                                c.insert("raw:soda_ash".into(), d.soda_kg * soda_price * per_t);
                                leg(&mut c, "soda_ash", d.soda_kg, rate, &sodas[soda_i], false);
                            }
                            c.insert(
                                "raw:limestone".into(),
                                d.limestone_kg
                                    * mine_cost(&limes[li].source, d.limestone_kg)?
                                    * per_t,
                            );
                            leg(
                                &mut c,
                                "limestone",
                                d.limestone_kg,
                                lime_rate,
                                &limes[li].source,
                                false,
                            );
                            let fuel_name = kind.kind.code();
                            c.insert(
                                format!("fuel:{fuel_name}"),
                                d.fuel_kg * fuel_cost(&fuel.source, kind, d.fuel_kg)? * per_t,
                            );
                            let fuel_material: &'static str = match kind.kind {
                                KilnFuel::Coal => "coal",
                                KilnFuel::Wood => "wood",
                                KilnFuel::Charcoal => "charcoal",
                            };
                            leg(
                                &mut c,
                                fuel_material,
                                d.fuel_kg,
                                fuel_rate,
                                &fuel.source,
                                false,
                            );
                            if let Some(rate) = product_rate {
                                leg(&mut c, product_item, d.product_kg, rate, &city_source, true);
                            }
                            c.insert("wages".into(), stage_cost.wages * per_t);
                            c.insert("upkeep".into(), stage_cost.upkeep * per_t);
                            c.insert("capital".into(), stage_cost.capital * per_t);
                            let total: f64 = c.values().sum();
                            if !total.is_finite() {
                                continue;
                            }
                            if best.as_ref().is_none_or(|b| total < b.total_cost_per_t) {
                                best = Some(KilnEstimate {
                                    total_cost_per_t: total,
                                    costs: c,
                                    fuel: kind.kind,
                                    fuel_t_per_t: d.fuel_kg * per_t / 1000.0,
                                    product_t_per_day: d.product_kg / 1000.0,
                                    legs,
                                });
                            }
                        }
                    }
                }
                sites_of[si].push(KilnSite {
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
        Ok(KilnComparison {
            product,
            unestimated: false,
            before: KilnStage {
                furnace: stage_furnaces[0],
                sites: before,
            },
            after: KilnStage {
                furnace: stage_furnaces[1],
                sites: after,
            },
        })
    }
}
