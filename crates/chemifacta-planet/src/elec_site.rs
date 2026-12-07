//! ELEC2d (docs/design/elec2-chloralkali.md decision 7 and the added
//! decision 5): the location comparison of caustic soda by salt
//! electrolysis (「苛性ソーダ（食塩の電気分解）」), its power from steam or a
//! water wheel.
//!
//! For every candidate point of the shown region: the cost of one tonne of
//! pure NaOH from a power house and a cell house with its chamber on that
//! point, per day of 24 hours. Steam: the single engine on 27 cells, the
//! Corliss engine on 150 and the compound engine on 300 (the cheapest per
//! tonne is shown); water: the wheel on 27, 150 and 300 cells where its
//! reach can give the power (ELEC2d.1), on a river cell with a fall (the
//! ten river cells with the most power join the road candidates).
//! Each takes the cheaper anode, draw-off strength (1, 1.5 or 2 mol/L) and
//! finishing. The engine is rated at the load, the chamber sized to the day's
//! bleaching powder.
//!
//! Only what the player knows enters (LOC2's rule): coal of a surveyed
//! deposit; salt from the player's saltworks or a surveyed salt lake
//! (analysed NaCl of 10 g/L or more) at its region's salt price; quicklime
//! from the player's lime kilns or the shown city's market. The bleaching
//! powder's and the caustic's freight to the shown city is counted; their
//! sales are not taken off. The estimate at the historical direct current of
//! 3.3 to 3.8 MWh per tonne of NaOH is given beside it (ELEC2c's answer 1:
//! the model's cell voltage is below the historical one).
//!
//! Simplifications: the salt is taken as pure NaCl; the quicklime is
//! weighed by its free CaO (`reagent_estimate`); the brine's water is free.
use std::collections::{BTreeMap, BTreeSet};

use chemifacta_core::{
    electro::{FARADAY_C_PER_MOL, chlor_alkali::AnodeMaterial},
    metallurgy::lot::species_molar_mass_formula,
    power::{self, Engine},
};
use chemifacta_economy::{
    EconomyConfig, Ware, WareSettings,
    regional::{
        FactoryProduct,
        haul::Haul,
        works::{
            self, CausticFinish, CellHousePlan, ChlorAlkaliInput, ChlorAlkaliSettings, KilnFuel,
            PowerHouseInput, WaterWheelSite, WorksKind,
        },
    },
};
use chemifacta_world::{Cell, Position, Property, Substance, SurveyTarget};

use crate::{
    HOME_REGION, InterRegionNetwork, IronSource, PlanetError, RegionNumber, Result, World,
    kiln_site::{FuelKind, Source, collect_kiln_sources, elements, fuel_unit_cost, invalid},
};

/// Where the direct current comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    Steam,
    Water,
}
impl PowerMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Water => "water",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "steam" => Some(Self::Steam),
            "water" => Some(Self::Water),
            _ => None,
        }
    }
    /// The engines and cell counts compared (added decision 5; ELEC2d.1: the
    /// wheel at the same three, where its reach can give the power).
    pub(crate) fn sizes(self) -> &'static [(Engine, u32)] {
        match self {
            Self::Steam => &[
                (Engine::SingleExhaust, 27),
                (Engine::Corliss, 150),
                (Engine::Compound, 300),
            ],
            Self::Water => &[
                (Engine::WaterWheel, 27),
                (Engine::WaterWheel, 150),
                (Engine::WaterWheel, 300),
            ],
        }
    }
}

/// The historical direct current per tonne of NaOH, MWh.
pub const HISTORICAL_MWH_PER_T: (f64, f64) = (3.3, 3.8);
/// River cells (by wheel power) that join the road candidates.
const WHEEL_CELLS: usize = 10;
/// A lake with at least this much dissolved NaCl is a salt source, mg/L
/// [provisional].
const SALT_LAKE_MG_PER_L: u64 = 10_000;
/// Synthetic ids of the river cells that are not road candidates.
pub const RIVER_SITE_BASE: u64 = 1 << 40;
const DAYS_PER_YEAR: f64 = 365.0;
/// Construction spread over 10 years, as the other studies.
const CAPITAL_DAYS: f64 = 3650.0;

/// One input or product, per tonne of NaOH.
#[derive(Debug, Clone, PartialEq)]
pub struct ElecLeg {
    /// `salt`, `quicklime`, `coal`, or outgoing `bleaching_powder`,
    /// `caustic_soda`, `caustic_liquor`.
    pub material: &'static str,
    pub kg_per_t: f64,
    pub km: f64,
    pub cost_per_t: f64,
    pub source: IronSource,
    pub outgoing: bool,
}

/// The configuration an estimate is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElecDesign {
    pub power: PowerHouseInput,
    pub cells: ChlorAlkaliInput,
    pub chamber_floor_m2: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElecEstimate {
    /// Silver per tonne of pure NaOH.
    pub total_cost_per_t: f64,
    /// `raw:salt`, `raw:quicklime`, `fuel:coal`, `transport:<material>`,
    /// `anodes`, `wages`, `upkeep`, `capital`.
    pub costs: BTreeMap<String, f64>,
    pub design: ElecDesign,
    pub dc_mwh_per_t: f64,
    pub coal_t_per_t: f64,
    pub naoh_t_per_day: f64,
    pub bleach_t_per_t: f64,
    /// The water wheel's head, m.
    pub head_m: Option<f64>,
    /// The same design at 3.3 and 3.8 MWh of DC per tonne of NaOH (the
    /// cheapest design that fits where the site cannot give it that).
    pub historical_low_per_t: Option<f64>,
    pub historical_high_per_t: Option<f64>,
    pub legs: Vec<ElecLeg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElecSite {
    /// The road candidate's node id, or a synthetic id for a river cell.
    pub site: u64,
    pub position: Position,
    pub estimate: Option<ElecEstimate>,
    /// No estimate only because today's river is too low for the wheel.
    pub low_water: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElecComparison {
    pub mode: PowerMode,
    /// 「苛性ソーダの費用は、食塩と石炭（水車なら川）を調べるまで見積もれ
    /// ません。」
    pub unestimated: bool,
    /// Cheapest first, then by site; sites without an estimate last.
    pub sites: Vec<ElecSite>,
    /// The whole study is without one because the river is too low today.
    pub low_water: bool,
}

pub(crate) struct Candidate {
    pub(crate) engine: Engine,
    pub(crate) cells: u32,
    pub(crate) anode: AnodeMaterial,
    pub(crate) draw_centimol: u32,
    pub(crate) finish: CausticFinish,
    pub(crate) plan: CellHousePlan,
}

pub(crate) fn molar(formula: &str) -> Result<f64> {
    species_molar_mass_formula(formula, elements()?).map_err(invalid)
}

/// A day's flows of one option with its direct current (the model's, or
/// `mwh_per_t` of NaOH).
pub(crate) struct Flows {
    pub(crate) naoh_kg: f64,
    pub(crate) dc_kwh: f64,
    pub(crate) rated_kw: u32,
    pub(crate) steam_kg: f64,
    pub(crate) pan_coal_water_kg: f64,
    pub(crate) salt_kg: f64,
    pub(crate) lime_cao_kg: f64,
    pub(crate) bleach_kg: f64,
    pub(crate) product_kg: f64,
    pub(crate) product: &'static str,
}

/// A day's flows of one option, its power house also giving `extra_kwh` to
/// another load of the cell (HP1d's electric compressor).
pub(crate) fn flows(
    o: &Candidate,
    mwh_per_t: Option<f64>,
    extra_kwh: f64,
) -> Result<Option<Flows>> {
    let current =
        chemifacta_core::electro::chlor_alkali::works::cell_current_a().map_err(invalid)?;
    let faradays = f64::from(o.cells) * current * 86_400.0 / FARADAY_C_PER_MOL;
    let p = &o.plan.template.per_faraday;
    let naoh_kg = p.product.oh_mol * faradays * molar("NaOH")?;
    let dc_kwh = match mwh_per_t {
        Some(m) => m * naoh_kg,
        None => p.electric_j * faradays / 3.6e6,
    };
    let load = (dc_kwh + extra_kwh) / 24.0;
    let settings = power::settings().map_err(invalid)?;
    let (low, high) = settings.rating_range(o.engine);
    if load > high as f64 {
        return Ok(None);
    }
    let rated_kw = (load.ceil() as u64).clamp(low, high) as u32;
    let steam_kg = match settings.engine(o.engine) {
        Some(s) => {
            power::steam_kg(s, f64::from(rated_kw), dc_kwh + extra_kwh, 24.0).map_err(invalid)?
        }
        None => 0.0,
    };
    let exhaust_j = match settings.engine(o.engine) {
        Some(s) if s.exhaust_heat => {
            steam_kg
                * settings.boiler.exhaust_latent_j_per_kg
                * settings.boiler.exhaust_usable_share
        }
        _ => 0.0,
    };
    let pan = &ChlorAlkaliSettings::bundled()?.pan;
    // ELEC2d.1: the exhaust only takes the shallow pans' share; a fire the
    // rest.
    let (evaporated_mol, exhaust_share_mol) = o.plan.pan.as_ref().map_or((0.0, 0.0), |s| {
        (s.evaporated_water_mol, s.exhaust_water_mol)
    });
    let water = molar("H2O")?;
    let by_exhaust_kg =
        (exhaust_share_mol * faradays * water).min(exhaust_j / pan.water_latent_j_per_kg);
    let pan_coal_water_kg = (evaporated_mol * faradays * water - by_exhaust_kg).max(0.0);
    let (product, product_kg) = match o.finish {
        CausticFinish::OpenPan => ("caustic_soda", naoh_kg / pan.product_naoh_mass_fraction),
        CausticFinish::Liquor => {
            let l = &p.product;
            let kg = (l.water_mol * molar("H2O")?
                + l.oh_mol * molar("NaOH")?
                + (l.cl_mol + l.salt_solid_mol) * molar("NaCl")?
                + l.chlorate_mol * molar("NaClO3")?)
                * faradays;
            ("caustic_liquor", kg)
        }
    };
    Ok(Some(Flows {
        naoh_kg,
        dc_kwh,
        rated_kw,
        steam_kg,
        pan_coal_water_kg,
        salt_kg: o.plan.salt_mol * faradays * molar("NaCl")?,
        lime_cao_kg: o.plan.lime_ca_mol * faradays * molar("CaO")?,
        bleach_kg: o.plan.bleach_kg * faradays,
        product_kg,
        product,
    }))
}

/// A source with its delivered freight, silver per kg, and km.
#[derive(Clone)]
pub(crate) struct Delivered {
    pub(crate) source: IronSource,
    pub(crate) rate: (f64, f64),
}

pub(crate) struct SiteInputs<'a> {
    /// The delivered salt and its price, silver per kg; `None` for a study
    /// that takes no salt.
    pub(crate) salt: Option<(Delivered, f64)>,
    pub(crate) lime: Delivered,
    pub(crate) lime_price: f64,
    pub(crate) lime_free_share: f64,
    pub(crate) coal: Vec<(Delivered, &'a FuelKind)>,
    pub(crate) product_rate: Option<(f64, f64)>,
    pub(crate) city: IronSource,
    pub(crate) wheel: Option<(WaterWheelSite, f64)>,
}

/// Freight, silver per kg, and km.
pub(crate) type Rate = (f64, f64);

/// The freight of a list of known sources to a shown region's points: within
/// it by road from the point; from another region by its road to its city,
/// the route, and the road (ELEC2d's rule).
pub(crate) struct FreightTable {
    number: RegionNumber,
    pub(crate) all: Vec<(&'static str, IronSource)>,
    to_city: Vec<Option<(f64, f64)>>,
    between: BTreeMap<(RegionNumber, &'static str), Option<(f64, f64)>>,
    shown_road: Haul,
    targets: Vec<Position>,
}

impl FreightTable {
    pub(crate) fn new(
        world: &World,
        number: RegionNumber,
        all: Vec<(&'static str, IronSource)>,
        city_position: Position,
    ) -> Result<Self> {
        let shown = world.region(number)?;
        let mut roads: BTreeMap<RegionNumber, Haul> = BTreeMap::new();
        for (&n, s) in world.regions() {
            roads.insert(n, s.industry().haul(s.region())?);
        }
        let mut to_city: Vec<Option<(f64, f64)>> = Vec::with_capacity(all.len());
        for (_, source) in &all {
            let n = source.region;
            if n == number {
                to_city.push(Some((0.0, 0.0)));
                continue;
            }
            let road = roads
                .get_mut(&n)
                .ok_or(PlanetError::Missing("region road"))?;
            let at_city = road.city;
            let other = world.region(n)?.region();
            to_city.push(road.rates_from(other, source.position, &[at_city])?[0]);
        }
        let catalog = shown.industry().logistics().catalog();
        let mut between: BTreeMap<(RegionNumber, &'static str), Option<(f64, f64)>> =
            BTreeMap::new();
        for (cargo, source) in &all {
            let n = source.region;
            if n != number {
                between.entry((n, *cargo)).or_insert_with(|| {
                    InterRegionNetwork::cargo_freight(world.config(), catalog, n, number, cargo)
                        .ok()
                        .map(|f| (f.freight_per_kg, f.distance_km as f64))
                });
            }
        }
        let shown_road = roads
            .remove(&number)
            .ok_or(PlanetError::Missing("region road"))?;
        let mut targets: Vec<Position> = all
            .iter()
            .map(|(_, s)| {
                if s.region == number {
                    s.position
                } else {
                    city_position
                }
            })
            .collect();
        targets.push(city_position);
        Ok(Self {
            number,
            all,
            to_city,
            between,
            shown_road,
            targets,
        })
    }

    /// Each source's freight to `at`, and the freight from `at` to the shown
    /// city.
    pub(crate) fn at(
        &mut self,
        region: &chemifacta_world::Region,
        at: Position,
    ) -> Result<(Vec<Option<Rate>>, Option<Rate>)> {
        let rates = self.shown_road.rates_from(region, at, &self.targets)?;
        let delivered = self
            .all
            .iter()
            .enumerate()
            .map(|(i, (cargo, source))| {
                let here = rates[i]?;
                if source.region == self.number {
                    return Some(here);
                }
                let (c1, k1) = self.to_city[i]?;
                let (c2, k2) = self
                    .between
                    .get(&(source.region, *cargo))
                    .copied()
                    .flatten()?;
                Some((c1 + c2 + here.0, k1 + k2 + here.1))
            })
            .collect();
        Ok((delivered, rates[self.all.len()]))
    }
}

/// Each candidate point's site number, place and estimate.
pub(crate) type SiteEstimates<T> = Vec<(u64, Position, Option<T>)>;

/// Where today's river is too low for a wheel (the study's other sources
/// being known): the points that would have an estimate with water enough,
/// and whether that leaves the whole study without one.
#[derive(Debug, Default)]
pub(crate) struct LowWater {
    pub(crate) sites: BTreeSet<u64>,
    pub(crate) study: bool,
}

impl World {
    /// The water wheel `at` could carry and its power, kW.
    pub(crate) fn wheel_at(
        &self,
        number: RegionNumber,
        at: Position,
    ) -> Result<Option<(WaterWheelSite, f64)>> {
        let shown = self.region(number)?;
        let region = shown.region();
        let grid = shown
            .industry()
            .environment()
            .world_grid()
            .ok_or(PlanetError::Missing("water grid"))?;
        let wheel = || -> Option<(WaterWheelSite, f64)> {
            let site = works::water_wheel_site(region, at).ok()?;
            grid.land_cell_at(at)?;
            let node = grid.water_node_at(at)?;
            let flow = shown.industry().reach_flow_m3_s(node);
            let share = power::settings().ok()?.water_wheel.intake_share;
            let kw = power::water_power_kw(share * flow, site.head_m).ok()?;
            Some((site, kw))
        };
        Ok(wheel())
    }

    /// The candidate points of region `number`: its road candidates and, for
    /// the wheel, the river cells with the most power.
    pub(crate) fn power_points(
        &self,
        number: RegionNumber,
        mode: PowerMode,
    ) -> Result<Vec<(u64, Position)>> {
        let shown = self.region(number)?;
        let region = shown.region();
        let terrain = region.truth().terrain();
        let candidates = shown.industry().site_candidates(region)?;
        let mut points: Vec<(u64, Position)> = candidates
            .iter()
            .map(|&(id, p)| (u64::from(id.0), p))
            .collect();
        if mode == PowerMode::Water {
            let cells: BTreeSet<(u32, u32)> = region
                .truth()
                .rivers()
                .iter()
                .flat_map(|r| r.path.iter().map(|c| (c.x, c.z)))
                .collect();
            let taken: BTreeSet<(u32, u32)> = points
                .iter()
                .filter_map(|&(_, p)| terrain.cell_at(p).map(|c| (c.x, c.z)))
                .collect();
            let mut best: Vec<(f64, (u32, u32), Position)> = Vec::new();
            for (x, z) in cells {
                if taken.contains(&(x, z)) {
                    continue;
                }
                let Some(p) = terrain.position(Cell { x, z }) else {
                    continue;
                };
                let Some((_, kw)) = self.wheel_at(number, p)? else {
                    continue;
                };
                if kw > 0.0 {
                    best.push((kw, (x, z), p));
                }
            }
            best.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            for (_, (x, z), p) in best.into_iter().take(WHEEL_CELLS) {
                let id = RIVER_SITE_BASE + u64::from(z) * u64::from(terrain.side()) + u64::from(x);
                points.push((id, p));
            }
        }
        Ok(points)
    }

    /// The candidate points of region `number` and, at each, the known
    /// sources and their delivered freight (ELEC2d's rule), each point's
    /// estimate by `estimate`. Whether any source is missing altogether,
    /// then every point's estimate.
    pub(crate) fn power_site_estimates<T>(
        &self,
        number: RegionNumber,
        mode: PowerMode,
        estimate: impl FnMut(&SiteInputs<'_>) -> Result<Option<T>>,
    ) -> Result<(bool, SiteEstimates<T>, LowWater)> {
        self.power_site_estimates_with(number, mode, true, estimate)
    }

    /// As `power_site_estimates`; without `needs_salt` no salt is looked for,
    /// so a study that takes none does not wait for a salt source.
    pub(crate) fn power_site_estimates_with<T>(
        &self,
        number: RegionNumber,
        mode: PowerMode,
        needs_salt: bool,
        mut estimate: impl FnMut(&SiteInputs<'_>) -> Result<Option<T>>,
    ) -> Result<(bool, SiteEstimates<T>, LowWater)> {
        let shown = self.region(number)?;
        let region = shown.region();
        let env = shown.industry().environment();
        let grid = env.world_grid().ok_or(PlanetError::Missing("water grid"))?;
        let points = self.power_points(number, mode)?;

        // The known sources.
        let carbonized = BTreeSet::new();
        let collected = collect_kiln_sources(self, false, &carbonized)?;
        let kinds = collected.kinds;
        let coals: Vec<Source> = collected
            .fuels
            .into_iter()
            .filter(|f| f.fuel.is_some_and(|k| kinds[k].kind == KilnFuel::Coal))
            .collect();
        let eco_cfg = EconomyConfig::bundled()?;
        let home_salt_price = eco_cfg
            .market_prices
            .iter()
            .find(|p| p.component == "NaCl")
            .map(|p| p.silver_per_kg)
            .ok_or(PlanetError::Missing("salt price"))?;
        let mut salts: Vec<(IronSource, f64)> = Vec::new();
        for (&n, s) in self.regions() {
            let price = if n == HOME_REGION {
                home_salt_price
            } else {
                self.city_market_settings(n)?
                    .salt_price_per_kg
                    .unwrap_or(home_salt_price)
            };
            for f in s.industry().factories().values() {
                if f.product() == FactoryProduct::Salt {
                    salts.push((
                        IronSource {
                            region: n,
                            position: f.position,
                            deposit: None,
                        },
                        price,
                    ));
                }
            }
            for report in s.region().knowledge().reports() {
                let salty = matches!(report.target, SurveyTarget::Lake(_))
                    && report.measurements.iter().any(|m| {
                        m.property == Property::DissolvedComponentMgPerWaterLiter(Substance::NaCl)
                            && m.estimate.value >= SALT_LAKE_MG_PER_L
                    });
                let at = IronSource {
                    region: n,
                    position: report.area.center,
                    deposit: None,
                };
                if salty && !salts.iter().any(|(x, _)| *x == at) {
                    salts.push((at, price));
                }
            }
        }
        if !needs_salt {
            salts.clear();
        }
        let unestimated_sources =
            (needs_salt && salts.is_empty()) || (mode == PowerMode::Steam && coals.is_empty());
        if unestimated_sources {
            return Ok((
                true,
                points
                    .into_iter()
                    .map(|(site, position)| (site, position, None))
                    .collect(),
                LowWater::default(),
            ));
        }

        let city_position = shown.industry().warehouse_position(region)?;
        let city = IronSource {
            region: number,
            position: city_position,
            deposit: None,
        };
        let lime_price = WareSettings::bundled(Ware::Lime)?.reference_price_per_kg;
        let mut limes = vec![city.clone()];
        let mut lime_shares = vec![self.estimate_quicklime(number)?.free_share];
        for (&n, s) in self.regions() {
            for w in s.industry().works().values() {
                if w.kind == WorksKind::LimeKiln {
                    limes.push(IronSource {
                        region: n,
                        position: w.position,
                        deposit: None,
                    });
                    lime_shares.push(self.estimate_quicklime(n)?.free_share);
                }
            }
        }

        // Freight: within the shown region by road from the site; from
        // another region by its road to its city, the route, and the road.
        let mut all: Vec<(&'static str, IronSource)> = Vec::new();
        for (s, _) in &salts {
            all.push(("salt", s.clone()));
        }
        let i_lime = all.len();
        for s in &limes {
            all.push(("quicklime", s.clone()));
        }
        let i_coal = all.len();
        for f in &coals {
            all.push(("coal", f.source.clone()));
        }
        let mut freight = FreightTable::new(self, number, all, city_position)?;

        let mut sites = Vec::with_capacity(points.len());
        let mut low_water = LowWater::default();
        for (site, at) in points {
            let wheel = if mode == PowerMode::Water {
                self.wheel_at(number, at)?
            } else {
                None
            };
            let land = grid.land_cell_at(at).is_some() && grid.water_node_at(at).is_some();
            if !land || (mode == PowerMode::Water && wheel.is_none()) {
                sites.push((site, at, None));
                continue;
            }
            let (delivered, product_rate) = freight.at(region, at)?;
            let all = &freight.all;
            let cheapest = |from: usize, to: usize, price: &dyn Fn(usize) -> f64| {
                (from..to)
                    .filter_map(|i| delivered[i].map(|r| (i, r)))
                    .min_by(|a, b| {
                        (a.1.0 + price(a.0))
                            .total_cmp(&(b.1.0 + price(b.0)))
                            .then(a.0.cmp(&b.0))
                    })
                    .map(|(i, rate)| {
                        (
                            i,
                            Delivered {
                                source: all[i].1.clone(),
                                rate,
                            },
                        )
                    })
            };
            let salt =
                cheapest(0, i_lime, &|i| salts[i].1).map(|(i, delivered)| (delivered, salts[i].1));
            let lime = (i_lime..i_coal)
                .filter_map(|i| delivered[i].map(|r| (i, r)))
                .min_by(|a, b| {
                    let per =
                        |x: &(usize, (f64, f64))| (lime_price + x.1.0) / lime_shares[x.0 - i_lime];
                    per(a).total_cmp(&per(b)).then(a.0.cmp(&b.0))
                })
                .map(|(i, rate)| {
                    (
                        lime_shares[i - i_lime],
                        Delivered {
                            source: all[i].1.clone(),
                            rate,
                        },
                    )
                });
            let coal: Vec<(Delivered, &FuelKind)> = (i_coal..all.len())
                .filter_map(|i| {
                    let kind = coals[i - i_coal].fuel.map(|k| &kinds[k])?;
                    Some((
                        Delivered {
                            source: all[i].1.clone(),
                            rate: delivered[i]?,
                        },
                        kind,
                    ))
                })
                .collect();
            let (true, Some((lime_free_share, lime))) = (salt.is_some() || !needs_salt, lime)
            else {
                sites.push((site, at, None));
                continue;
            };
            let mut inputs = SiteInputs {
                salt,
                lime,
                lime_price,
                lime_free_share,
                coal,
                product_rate,
                city: city.clone(),
                wheel,
            };
            let found = estimate(&inputs)?;
            // Without one: would water enough have given it? Then today's
            // flow is the reason.
            if found.is_none()
                && let Some((wheel_site, _)) = inputs.wheel
            {
                inputs.wheel = Some((wheel_site, f64::INFINITY));
                if estimate(&inputs)?.is_some() {
                    low_water.sites.insert(site);
                }
            }
            sites.push((site, at, found));
        }
        if mode == PowerMode::Water && sites.iter().all(|s| s.2.is_none()) {
            // A river with no water at all adds no point of its own.
            low_water.study = !low_water.sites.is_empty() || self.river_is_dry(number)?;
        }
        Ok((false, sites, low_water))
    }

    /// The region's rivers have a head somewhere, but today no power at any
    /// of those cells.
    fn river_is_dry(&self, number: RegionNumber) -> Result<bool> {
        let region = self.region(number)?.region();
        let terrain = region.truth().terrain();
        let mut head = false;
        for cell in region.truth().rivers().iter().flat_map(|r| r.path.iter()) {
            let Some(position) = terrain.position(*cell) else {
                continue;
            };
            match self.wheel_at(number, position)? {
                Some((_, kw)) if kw > 0.0 => return Ok(false),
                Some(_) => head = true,
                None => {}
            }
        }
        Ok(head)
    }

    /// ELEC2d: the caustic soda location comparison of region `number`.
    pub fn compare_elec_sites(
        &self,
        number: RegionNumber,
        mode: PowerMode,
    ) -> Result<ElecComparison> {
        let mut options = Vec::new();
        for &(engine, cells) in mode.sizes() {
            for anode in [AnodeMaterial::Magnetite, AnodeMaterial::Carbon] {
                for draw_centimol in [100, 150, 200] {
                    for finish in CausticFinish::ALL {
                        options.push(Candidate {
                            engine,
                            cells,
                            anode,
                            draw_centimol,
                            finish,
                            plan: works::cell_house_plan(
                                anode,
                                f64::from(draw_centimol) / 100.0,
                                finish,
                            )?,
                        });
                    }
                }
            }
        }

        let mut coal_unit: BTreeMap<(usize, u64), f64> = BTreeMap::new();
        let (unestimated, estimates, low) = self.power_site_estimates(number, mode, |inputs| {
            let mut best: Option<(ElecEstimate, usize)> = None;
            for (k, o) in options.iter().enumerate() {
                if let Some(est) = self.elec_estimate(o, None, inputs, &mut coal_unit)?
                    && best
                        .as_ref()
                        .is_none_or(|(b, _)| est.total_cost_per_t < b.total_cost_per_t)
                {
                    best = Some((est, k));
                }
            }
            let Some((mut est, k)) = best else {
                return Ok(None);
            };
            // The chosen design at a historical direct current; when its
            // load is more than the site's wheel or the engine can give,
            // the cheapest design that fits at that current.
            let mut at_mwh = |m: f64| -> Result<Option<f64>> {
                if let Some(e) = self.elec_estimate(&options[k], Some(m), inputs, &mut coal_unit)? {
                    return Ok(Some(e.total_cost_per_t));
                }
                let mut cheapest: Option<f64> = None;
                for o in &options {
                    if let Some(e) = self.elec_estimate(o, Some(m), inputs, &mut coal_unit)? {
                        cheapest = Some(
                            cheapest.map_or(e.total_cost_per_t, |c| c.min(e.total_cost_per_t)),
                        );
                    }
                }
                Ok(cheapest)
            };
            est.historical_low_per_t = at_mwh(HISTORICAL_MWH_PER_T.0)?;
            est.historical_high_per_t = at_mwh(HISTORICAL_MWH_PER_T.1)?;
            Ok(Some(est))
        })?;
        let mut sites: Vec<ElecSite> = estimates
            .into_iter()
            .map(|(site, position, estimate)| ElecSite {
                site,
                position,
                estimate,
                low_water: low.sites.contains(&site),
            })
            .collect();
        if !unestimated {
            sites.sort_by(|a, b| {
                let cost = |s: &ElecSite| {
                    s.estimate
                        .as_ref()
                        .map_or(f64::INFINITY, |e| e.total_cost_per_t)
                };
                cost(a).total_cmp(&cost(b)).then(a.site.cmp(&b.site))
            });
        }
        Ok(ElecComparison {
            mode,
            low_water: low.study,
            unestimated: unestimated || sites.iter().all(|s| s.estimate.is_none()),
            sites,
        })
    }

    /// One option at one site (None: the engine cannot carry the load, the
    /// wheel's river cannot give it, or no coal reaches).
    fn elec_estimate(
        &self,
        o: &Candidate,
        mwh_per_t: Option<f64>,
        at: &SiteInputs<'_>,
        coal_unit: &mut BTreeMap<(usize, u64), f64>,
    ) -> Result<Option<ElecEstimate>> {
        let Some(f) = flows(o, mwh_per_t, 0.0)? else {
            return Ok(None);
        };
        let power_input = PowerHouseInput {
            engine: o.engine,
            rated_kw: f.rated_kw,
            fuel: KilnFuel::Coal,
        };
        let wheel_site = match o.engine {
            Engine::WaterWheel => {
                let Some((site, kw)) = at.wheel else {
                    return Ok(None);
                };
                if f.dc_kwh / 24.0 > kw + 1e-9 {
                    return Ok(None);
                }
                Some(site)
            }
            _ => None,
        };
        let cells_settings = ChlorAlkaliSettings::bundled()?;
        let cells = ChlorAlkaliInput {
            cells: o.cells,
            anode: o.anode,
            draw_centimol_per_l: o.draw_centimol,
            finish: o.finish,
        };
        let floor = (f.bleach_kg / 1000.0 * cells_settings.chamber.floor_m2_per_t_bleach_per_day)
            .ceil()
            .max(1.0) as u32;
        let power_silver = works::power_house_silver(power_input, wheel_site)?;
        let construction = power_silver
            + cells_settings.construction_silver(cells)?
            + cells_settings.chamber_silver(floor);
        let crew = power::settings().map_err(invalid)?.crew(o.engine)
            + cells_settings.crew(o.cells, Some(floor));
        let economy = self.economy();
        let works_settings = works::WorksSettings::bundled()?;
        let per_t = 1000.0 / f.naoh_kg;
        let mut costs: BTreeMap<String, f64> = BTreeMap::new();
        let mut legs = Vec::new();
        let mut leg = |costs: &mut BTreeMap<String, f64>,
                       material: &'static str,
                       kg: f64,
                       rate: (f64, f64),
                       source: &IronSource,
                       outgoing: bool| {
            let cost = kg * rate.0 * per_t;
            *costs.entry(format!("transport:{material}")).or_insert(0.0) += cost;
            legs.push(ElecLeg {
                material,
                kg_per_t: kg * per_t,
                km: rate.1,
                cost_per_t: cost,
                source: source.clone(),
                outgoing,
            });
        };
        let Some((salt, salt_price)) = &at.salt else {
            return Ok(None);
        };
        costs.insert("raw:salt".into(), f.salt_kg * salt_price * per_t);
        leg(
            &mut costs,
            "salt",
            f.salt_kg,
            salt.rate,
            &salt.source,
            false,
        );
        let quicklime_kg = f.lime_cao_kg / at.lime_free_share;
        costs.insert("raw:quicklime".into(), quicklime_kg * at.lime_price * per_t);
        leg(
            &mut costs,
            "quicklime",
            quicklime_kg,
            at.lime.rate,
            &at.lime.source,
            false,
        );
        // Coal for the boiler and what the exhaust leaves of the pan.
        let boiler_j = power::boiler_heat_j(f.steam_kg).map_err(invalid)?;
        let pan = &cells_settings.pan;
        let pan_j =
            f.pan_coal_water_kg * pan.reference_coal_j_per_kg / pan.water_kg_per_kg_reference_coal;
        let mut coal_kg = 0.0;
        if boiler_j + pan_j > 0.0 {
            let mut best: Option<(f64, f64, &Delivered)> = None;
            for (i, (delivered, kind)) in at.coal.iter().enumerate() {
                let kg = (boiler_j + pan_j) / kind.heat.combustion_j_per_kg;
                let key = (i, (kg * 1000.0).round() as u64);
                let unit = match coal_unit.get(&key) {
                    Some(u) => *u,
                    None => {
                        let u = fuel_unit_cost(self, economy, &delivered.source, kind, kg)?;
                        coal_unit.insert(key, u);
                        u
                    }
                };
                let cost = kg * (unit + delivered.rate.0);
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, kg, delivered));
                }
            }
            let Some((cost, kg, delivered)) = best else {
                return Ok(None);
            };
            coal_kg = kg;
            costs.insert("fuel:coal".into(), (cost - kg * delivered.rate.0) * per_t);
            leg(
                &mut costs,
                "coal",
                kg,
                delivered.rate,
                &delivered.source,
                false,
            );
        }
        if let Some(rate) = at.product_rate {
            leg(
                &mut costs,
                "bleaching_powder",
                f.bleach_kg,
                rate,
                &at.city,
                true,
            );
            leg(&mut costs, f.product, f.product_kg, rate, &at.city, true);
        } else {
            return Ok(None);
        }
        let life_years = match o.anode {
            AnodeMaterial::Magnetite => cells_settings.cell.magnetite_life_years,
            AnodeMaterial::Carbon => cells_settings.cell.carbon_life_years,
        };
        let anodes_a_day =
            cells_settings.anode_replacement_silver(cells) as f64 / (life_years * DAYS_PER_YEAR);
        costs.insert("anodes".into(), anodes_a_day * per_t);
        costs.insert("wages".into(), economy.labor_quote(crew)? as f64 * per_t);
        costs.insert(
            "upkeep".into(),
            works_settings.upkeep_per_day(construction)? as f64 * per_t,
        );
        costs.insert("capital".into(), construction as f64 / CAPITAL_DAYS * per_t);
        let total: f64 = costs.values().sum();
        if !total.is_finite() {
            return Ok(None);
        }
        Ok(Some(ElecEstimate {
            total_cost_per_t: total,
            costs,
            design: ElecDesign {
                power: power_input,
                cells,
                chamber_floor_m2: floor,
            },
            dc_mwh_per_t: f.dc_kwh / f.naoh_kg,
            coal_t_per_t: coal_kg / f.naoh_kg,
            naoh_t_per_day: f.naoh_kg / 1000.0,
            bleach_t_per_t: f.bleach_kg / f.naoh_kg,
            head_m: wheel_site.map(|s| s.head_m),
            historical_low_per_t: None,
            historical_high_per_t: None,
            legs,
        }))
    }
}
