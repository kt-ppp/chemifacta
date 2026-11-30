//! ELEC2d (docs/design/elec2-chloralkali.md decisions 1 and 2, POW1a option
//! B): power houses and the day's direct current.
//!
//! A power house makes direct current only for the loads of its own terrain
//! cell (250 m square; there is no transmission yet), in the order the loads
//! were built. All loads start the day together, so a power house's free
//! capacity for a later load is its capacity less the earlier loads' powers
//! [simplification]. A load larger than what is free runs part of its cells
//! for longer; one that cannot get its energy in 24 hours runs fewer hours.
//!
//! A steam engine's day is integrated over its loads (`chemifacta_core::power`
//! part load). Fuel comes from the warehouse, boiler water from the river of
//! its cell: the steam lost goes to the air and the blowdown returns with all
//! the feed water's dissolved matter. A compound engine's condenser water
//! passes through [simplification: its warmth is not tracked]. A water wheel
//! takes water from its reach and returns all of it downstream, so it moves
//! no water in the accounts.

use super::*;
use chemifacta_core::{
    kiln,
    power::{self, Engine},
};
use chemifacta_environment::Micrograms;

/// What the player chooses for a power house.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerHouseInput {
    pub engine: Engine,
    /// Rated direct current, kW.
    pub rated_kw: u32,
    /// The boiler's fuel (unused by a water wheel).
    pub fuel: KilnFuel,
}

/// A water wheel's site: the head and the civil works' price.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterWheelSite {
    pub head_m: f64,
    /// Fall over distance of the reach the canal follows.
    pub slope: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerHouseState {
    pub input: PowerHouseInput,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel: Option<WaterWheelSite>,
}

/// Why a power house gave less than its rating or its loads asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerLimit {
    /// 「川の水が足りないため、出力が落ちています。」
    Water,
    /// 「倉庫に燃料がないため、止まっています。」
    Fuel,
}
impl PowerLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::Water => "water",
            Self::Fuel => "fuel",
        }
    }
}

/// A power house's last day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerRecord {
    /// Direct current given, kWh, and the power while its loads ran, kW.
    pub kwh: f64,
    pub power_kw: f64,
    /// What it could give today (less than the rating when water is short).
    pub capacity_kw: f64,
    pub fuel_kg: f64,
    /// Water drawn: boiler feed and condenser water, t.
    pub water_t: f64,
    /// Heat of the exhaust steam a pan could use, and what one used, GJ.
    pub exhaust_gj: f64,
    pub exhaust_used_gj: f64,
    /// Water wheel: head, m, and the canal's flow, m3/s.
    #[serde(default)]
    pub head_m: f64,
    #[serde(default)]
    pub flow_m3_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<PowerLimit>,
}

/// A running power house during a day.
#[derive(Debug, Clone)]
pub(super) struct Supply {
    pub id: u64,
    cell: Cell,
    pub engine: Engine,
    pub rated_kw: f64,
    pub capacity_kw: f64,
    pub fuel: KilnFuel,
    pub water_node: Option<u32>,
    /// The loads so far: (kW, hours).
    loads: Vec<(f64, f64)>,
    /// The fuel burnt, the steam lost and the blowdown of the loads so far,
    /// released once when the day closes.
    burnt: Option<Lot>,
    lost_ug: u128,
    blowdown: Stock,
    pub steam_kg: f64,
    pub fuel_kg: f64,
    pub water_t: f64,
    pub exhaust_used_j: f64,
    pub head_m: f64,
    pub flow_m3_s: f64,
    /// Fuel freight, silver (unrounded).
    pub haul: f64,
    pub wages_silver: u64,
    pub limit: Option<PowerLimit>,
}

/// One power house's share of a load.
#[derive(Debug, Clone, Copy)]
pub(super) struct SupplyPart {
    pub index: usize,
    pub kw: f64,
    pub hours: f64,
    /// Extra steam the share takes, kg.
    pub steam_kg: f64,
}

#[derive(Debug, Clone)]
pub(super) struct PowerPlan {
    /// Hours of the whole load that can be given.
    pub hours: f64,
    pub parts: Vec<SupplyPart>,
    /// Exhaust heat a pan of the cell could use after this load, J.
    pub exhaust_j: f64,
}

#[derive(Debug, Clone, Default)]
pub(super) struct PowerPool {
    pub supplies: Vec<Supply>,
}

/// An engine's steam over a day of loads that all start together, kg.
fn day_steam_kg(engine: Engine, rated_kw: f64, loads: &[(f64, f64)]) -> Result<f64> {
    let settings = power::settings().map_err(error)?;
    let Some(s) = settings.engine(engine) else {
        return Ok(0.0);
    };
    let mut ends: Vec<f64> = loads.iter().map(|l| l.1).collect();
    ends.sort_by(f64::total_cmp);
    ends.dedup();
    let mut from = 0.0;
    let mut steam = 0.0;
    for to in ends {
        let kw: f64 = loads.iter().filter(|l| l.1 >= to).map(|l| l.0).sum();
        steam += power::steam_share(s, kw / rated_kw) * s.steam_kg_per_kwh * rated_kw * (to - from);
        from = to;
    }
    Ok(steam)
}

/// Usable exhaust heat of `steam_kg` from `engine`, J.
fn exhaust_j(engine: Engine, steam_kg: f64) -> Result<f64> {
    let settings = power::settings().map_err(error)?;
    Ok(match settings.engine(engine) {
        Some(s) if s.exhaust_heat => {
            steam_kg
                * settings.boiler.exhaust_latent_j_per_kg
                * settings.boiler.exhaust_usable_share
        }
        _ => 0.0,
    })
}

impl Supply {
    // Folded from +0: an empty sum of f64 is -0, which the screen would show.
    fn taken_kw(&self) -> f64 {
        self.loads.iter().fold(0.0, |sum, l| sum + l.0)
    }
    pub fn free_kw(&self) -> f64 {
        (self.capacity_kw - self.taken_kw()).max(0.0)
    }
    pub fn kwh(&self) -> f64 {
        self.loads.iter().fold(0.0, |sum, l| sum + l.0 * l.1)
    }
    pub fn record(&self) -> Result<PowerRecord> {
        Ok(PowerRecord {
            kwh: self.kwh(),
            power_kw: self.taken_kw(),
            capacity_kw: self.capacity_kw,
            fuel_kg: self.fuel_kg,
            water_t: self.water_t,
            exhaust_gj: exhaust_j(self.engine, self.steam_kg)? / 1e9,
            exhaust_used_gj: self.exhaust_used_j / 1e9,
            head_m: self.head_m,
            flow_m3_s: self.flow_m3_s,
            limit: self.limit,
        })
    }
}

impl PowerPool {
    /// What the power houses of `cell` can give a load of `load_kw` for
    /// `hours` today (nothing is taken yet).
    pub fn plan(&self, cell: Cell, load_kw: f64, hours: f64) -> Result<PowerPlan> {
        let here: Vec<usize> = (0..self.supplies.len())
            .filter(|&i| self.supplies[i].cell == cell)
            .collect();
        let mut shares = Vec::new();
        let mut left = load_kw;
        for &i in &here {
            let kw = left.min(self.supplies[i].free_kw());
            if kw > 1e-9 {
                left -= kw;
                shares.push((i, kw));
            }
        }
        let given: f64 = shares.iter().map(|s| s.1).sum();
        let granted = if given > 0.0 && load_kw > 0.0 {
            hours.min(24.0 * given / load_kw).max(0.0)
        } else {
            0.0
        };
        let mut parts = Vec::new();
        if granted > 0.0 {
            let run = (granted * load_kw / given).min(24.0);
            for (i, kw) in shares {
                let s = &self.supplies[i];
                let mut loads = s.loads.clone();
                loads.push((kw, run));
                let steam = day_steam_kg(s.engine, s.rated_kw, &loads)?;
                parts.push(SupplyPart {
                    index: i,
                    kw,
                    hours: run,
                    steam_kg: (steam - s.steam_kg).max(0.0),
                });
            }
        }
        let mut heat = 0.0;
        for &i in &here {
            let s = &self.supplies[i];
            let extra: f64 = parts
                .iter()
                .filter(|p| p.index == i)
                .map(|p| p.steam_kg)
                .sum();
            heat += (exhaust_j(s.engine, s.steam_kg + extra)? - s.exhaust_used_j).max(0.0);
        }
        Ok(PowerPlan {
            hours: granted,
            parts,
            exhaust_j: heat,
        })
    }

    /// Record a part's load (its fuel and water are the caller's).
    pub fn commit(&mut self, part: &SupplyPart) {
        let s = &mut self.supplies[part.index];
        s.loads.push((part.kw, part.hours));
        s.steam_kg += part.steam_kg;
    }

    /// Use `heat_j` of the cell's exhaust heat (earliest power house first).
    pub fn use_exhaust(&mut self, cell: Cell, heat_j: f64) -> Result<()> {
        let mut left = heat_j;
        for s in self.supplies.iter_mut().filter(|s| s.cell == cell) {
            let free = (exhaust_j(s.engine, s.steam_kg)? - s.exhaust_used_j).max(0.0);
            let take = left.min(free);
            s.exhaust_used_j += take;
            left -= take;
        }
        Ok(())
    }

    /// The canal flow already taken today at `node`, m3/s.
    fn wheel_flow(&self, node: u32) -> f64 {
        self.supplies
            .iter()
            .filter(|s| s.engine == Engine::WaterWheel && s.water_node == Some(node))
            .map(|s| s.flow_m3_s)
            .sum()
    }
}

/// The terrain cell of a position.
pub(super) fn terrain_cell(region: &Region, position: Position) -> Result<Cell> {
    region
        .truth()
        .terrain()
        .cell_at(position)
        .ok_or_else(|| refusal(WorksRefusal::NotLand))
}

/// A water wheel at `position`: refused off a river or without a fall. The
/// head is 90 % of the fall to the cell four cells downstream (or the last
/// one), the canal following the river.
pub fn water_wheel_site(region: &Region, position: Position) -> Result<WaterWheelSite> {
    let w = &power::settings().map_err(error)?.water_wheel;
    let terrain = region.truth().terrain();
    let cell = terrain_cell(region, position)?;
    if !region
        .truth()
        .rivers()
        .iter()
        .any(|r| r.path.contains(&cell))
    {
        return Err(refusal(WorksRefusal::NotRiver));
    }
    let mut end = cell;
    let mut distance_m = 0.0;
    for _ in 0..w.reach_cells {
        let Some(next) = terrain.downstream(end) else {
            break;
        };
        let dx = f64::from(next.x) - f64::from(end.x);
        let dz = f64::from(next.z) - f64::from(end.z);
        distance_m += dx.hypot(dz) * f64::from(terrain.spacing_m());
        end = next;
    }
    let top = terrain
        .elevation_mm(cell)
        .ok_or_else(|| error("wheel elevation"))?;
    let bottom = terrain
        .elevation_mm(end)
        .ok_or_else(|| error("wheel elevation"))?;
    if bottom >= top || distance_m <= 0.0 {
        return Err(refusal(WorksRefusal::NoHead));
    }
    let fall_m = f64::from(top - bottom) / 1000.0;
    Ok(WaterWheelSite {
        head_m: w.head_share * fall_m,
        slope: fall_m / distance_m,
    })
}

/// Construction of a power house, silver.
pub fn power_house_silver(input: PowerHouseInput, wheel: Option<WaterWheelSite>) -> Result<u64> {
    let settings = power::settings().map_err(error)?;
    let per_kw = match settings.engine(input.engine) {
        Some(s) => s.silver_per_kw,
        None => {
            let site = wheel.ok_or_else(|| error("water wheel without a site"))?;
            settings.water_wheel.machine_silver_per_kw
                + power::water_civil_silver_per_kw(site.slope).map_err(error)?
        }
    };
    per_kw
        .checked_mul(u64::from(input.rated_kw))
        .ok_or_else(|| error("construction overflow"))
}

/// A power house's rating within its engine's range.
pub(super) fn checked_power(input: PowerHouseInput) -> Result<PowerHouseInput> {
    let (low, high) = power::settings().map_err(error)?.rating_range(input.engine);
    if !(low..=high).contains(&u64::from(input.rated_kw)) {
        return Err(refusal(WorksRefusal::InvalidPower));
    }
    Ok(input)
}

/// The river water a steam engine's share of a load draws for its boiler, L.
fn boiler_liters(makeup_share: f64, blowdown_share: f64, steam_kg: f64) -> u64 {
    (steam_kg * (makeup_share + blowdown_share)).ceil().max(1.0) as u64
}

fn water_chemical() -> Result<Chemical> {
    Ok(Chemical::new("H2O", Phase::Liquid)?)
}

/// `kg` of water vapour as a flue list.
pub(super) fn steam_flue(kg: f64) -> Result<Vec<(Chemical, f64)>> {
    Ok(vec![(Chemical::new("H2O", Phase::Gas)?, kg)])
}

impl RegionalIndustry {
    /// The natural flow of the reach at `node` today, m3/s (0 off a reach).
    pub fn reach_flow_m3_s(&self, node: u32) -> f64 {
        let held = self
            .environment
            .water_node_stock(node)
            .map_or(0, |s| s.water_mass().0);
        let natural = self
            .environment
            .reach_holdup(node)
            .map_or(0, |m| m.0.min(held));
        // Micrograms of water a day to m3/s.
        natural as f64 / 1e9 / 1000.0 / 86_400.0
    }

    pub(super) fn power_house_ready(
        &self,
        works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        let state = works
            .power
            .as_ref()
            .ok_or_else(|| error("power house without state"))?;
        if state.input.engine == Engine::WaterWheel {
            let node = self.water_node_at_works(works.position)?;
            return Ok(if self.reach_flow_m3_s(node) > 0.0 {
                Ok(())
            } else {
                Err(WorksReason::NoRiverWater)
            });
        }
        if !self.kiln_fuel_held(state.input.fuel)? {
            return Ok(Err(WorksReason::NoFuel));
        }
        Ok(Ok(()))
    }

    /// Open a ready (and manned) power house for today's loads.
    pub(super) fn open_supply(
        &self,
        works: &Works,
        region: &Region,
        wages: u64,
        pool: &mut PowerPool,
    ) -> Result<()> {
        let state = works
            .power
            .as_ref()
            .ok_or_else(|| error("power house without state"))?;
        let settings = power::settings().map_err(error)?;
        let input = state.input;
        let rated = f64::from(input.rated_kw);
        let node = self
            .environment
            .world_grid()
            .and_then(|g| g.water_node_at(works.position));
        let mut capacity = rated;
        let mut limit = None;
        let (mut head, mut flow) = (0.0, 0.0);
        if input.engine == Engine::WaterWheel {
            let site = state.wheel.ok_or_else(|| error("wheel without a site"))?;
            let node = node.ok_or_else(|| error("wheel without water"))?;
            let canal = (settings.water_wheel.intake_share * self.reach_flow_m3_s(node)
                - pool.wheel_flow(node))
            .max(0.0);
            let wanted = power::water_flow_m3_s(rated, site.head_m).map_err(error)?;
            head = site.head_m;
            flow = wanted.min(canal);
            if flow + 1e-12 < wanted {
                capacity = power::water_power_kw(flow, head).map_err(error)?;
                limit = Some(PowerLimit::Water);
            }
        } else if let Some(s) = settings.engine(input.engine)
            && s.cooling_water_m3_per_kwh > 0.0
        {
            // The condenser's water must be in the river (it goes back).
            let river_m3 = node.map_or(0.0, |n| {
                self.reach_flow_m3_s(n) * 86_400.0 * settings.water_wheel.intake_share
            });
            let by_water = river_m3 / (s.cooling_water_m3_per_kwh * 24.0);
            if by_water < capacity {
                capacity = by_water;
                limit = Some(PowerLimit::Water);
            }
        }
        pool.supplies.push(Supply {
            id: works.id,
            cell: terrain_cell(region, works.position)?,
            engine: input.engine,
            rated_kw: rated,
            capacity_kw: capacity,
            fuel: input.fuel,
            water_node: node,
            loads: Vec::new(),
            burnt: None,
            lost_ug: 0,
            blowdown: Stock::default(),
            steam_kg: 0.0,
            fuel_kg: 0.0,
            water_t: 0.0,
            exhaust_used_j: 0.0,
            head_m: head,
            flow_m3_s: flow,
            haul: 0.0,
            wages_silver: wages,
            limit,
        });
        Ok(())
    }

    /// Fuel for `steam_kg` from a mix of `combustion_j_per_kg`, kg.
    pub(super) fn steam_fuel_kg(steam_kg: f64, combustion_j_per_kg: f64) -> Result<f64> {
        Ok(power::boiler_heat_j(steam_kg).map_err(error)? / combustion_j_per_kg)
    }

    /// The day's end of a power house: its fuel burnt, its steam to the air
    /// and its blowdown back to the river.
    pub(super) fn close_supply(
        &mut self,
        supply: &Supply,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
    ) -> Result<()> {
        let works = self
            .works
            .get(&supply.id)
            .cloned()
            .ok_or_else(|| error("power house"))?;
        if let Some(burnt) = &supply.burnt {
            self.burn_fuel(&works, supply.fuel, burnt, day, emissions)?;
        }
        if supply.lost_ug > 0 {
            self.emit_flue(
                &works,
                "boiler-steam",
                steam_flue(supply.lost_ug as f64 / 1e9)?,
                day,
                emissions,
            )?;
        }
        if let Some(node) = supply.water_node {
            self.emit_water(
                &works,
                node,
                "boiler-blowdown",
                supply.blowdown.clone(),
                day,
                emissions,
            )?;
        }
        Ok(())
    }

    /// The heat of combustion of the reachable fuel mix and its kg.
    pub(super) fn fuel_supply(
        &self,
        fuel: KilnFuel,
        road: &mut Haul,
        region: &Region,
        to: Position,
    ) -> Result<Option<(f64, f64)>> {
        let Some((lot, kg)) = self.fuel_reach(fuel, road, region, to)? else {
            return Ok(None);
        };
        let burn = kiln::fuel(&lot, elements()?).map_err(error)?;
        Ok(Some((burn.combustion_j_per_kg, kg)))
    }

    /// BUG1: whether every river withdrawal of a load's day fits: the
    /// works' own litres at `own`'s node and the boiler water of each steam
    /// engine's share (`run_supply`). It is exactly what the day draws, so a
    /// day that could draw it keeps its amounts.
    pub(super) fn day_water_fits(
        &self,
        pool: &PowerPool,
        parts: &[(SupplyPart, f64)],
        own: (u32, u64),
    ) -> Result<bool> {
        let settings = power::settings().map_err(error)?;
        let mut liters: BTreeMap<u32, u64> = BTreeMap::from([own]);
        for (part, _) in parts {
            let supply = &pool.supplies[part.index];
            let Some(s) = settings.engine(supply.engine) else {
                continue;
            };
            if part.steam_kg <= 0.0 {
                continue;
            }
            let Some(node) = supply.water_node else {
                return Ok(false);
            };
            let drawn = boiler_liters(
                s.makeup_share,
                settings.boiler.blowdown_share,
                part.steam_kg,
            );
            let at = liters.entry(node).or_insert(0);
            *at = at.saturating_add(drawn);
        }
        Ok(liters.into_iter().all(|(node, l)| {
            self.environment
                .water_node_stock(node)
                .map_or(0, |s| s.water_mass().0)
                >= u128::from(l) * 1_000_000_000
        }))
    }

    /// Run one power house's share of a load: take its fuel and draw its
    /// boiler water (burnt and released when the day closes). `fuel_kg` was
    /// found reachable. Returns the fuel's freight (silver, unrounded).
    pub(super) fn run_supply(
        &mut self,
        pool: &mut PowerPool,
        part: &SupplyPart,
        fuel_kg: f64,
        road: &mut Haul,
        region: &Region,
    ) -> Result<f64> {
        pool.commit(part);
        let supply = &pool.supplies[part.index];
        let (id, engine, fuel, node) = (supply.id, supply.engine, supply.fuel, supply.water_node);
        let settings = power::settings().map_err(error)?;
        let Some(s) = settings.engine(engine) else {
            return Ok(0.0);
        };
        if part.steam_kg <= 0.0 {
            return Ok(0.0);
        }
        let position = self
            .works
            .get(&id)
            .map(|w| w.position)
            .ok_or_else(|| error("power house"))?;
        let plan = self.fuel_take(fuel, fuel_kg, road, region, position)?;
        let freight = plan.freight();
        let burnt = self
            .take_fuel(&plan)?
            .ok_or_else(|| error("power house fuel"))?;
        let burnt_kg = lot_kg(&burnt)?;
        // Boiler water: what leaks and exhausts goes to the air, the
        // blowdown back to the river with the feed's dissolved matter.
        let node = node.ok_or_else(|| error("power house without water"))?;
        let lost_kg = part.steam_kg * s.makeup_share;
        let liters = boiler_liters(
            s.makeup_share,
            settings.boiler.blowdown_share,
            part.steam_kg,
        );
        let parcel = self.environment.extract_water(node, liters)?;
        self.works_account.inputs.add_stock(&parcel)?;
        let lost_ug = ((lost_kg * 1e9).floor() as u128).min(parcel.water_mass().0);
        let mut back = parcel;
        if lost_ug > 0 {
            let vapour = Stock::new([(water_chemical()?, Micrograms(lost_ug))])?;
            super::super::subtract(&mut back, &vapour)?;
        }
        let supply = &mut pool.supplies[part.index];
        supply.burnt = Some(match supply.burnt.take() {
            Some(held) => held.merged(&burnt).map_err(error)?,
            None => burnt,
        });
        supply.lost_ug += lost_ug;
        super::super::merge(&mut supply.blowdown, &back)?;
        supply.haul += freight;
        supply.fuel_kg += burnt_kg;
        supply.water_t +=
            liters as f64 / 1000.0 + part.kw * part.hours * s.cooling_water_m3_per_kwh;
        Ok(freight)
    }
}
