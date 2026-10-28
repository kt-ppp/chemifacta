//! Daily conservative transport, independent of display and economics.
//! Model assumptions, references and coupling contract: docs/environment/M13.md.
#![forbid(unsafe_code)]

mod air;
mod indicators;
mod material;
mod process;
mod world;

pub use air::*;
pub use indicators::*;
pub use material::*;
pub use world::WorldGrid;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Error {
    #[error("invalid environment input: {0}")]
    Invalid(String),
    #[error("environment quantity overflow")]
    Overflow,
    #[error("unsupported environment save version")]
    SaveVersion,
}
pub(crate) fn ensure(ok: bool, message: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(message.into()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum WaterKind {
    /// Mix entire daily inflow with resident stock; discharge that inflow's
    /// solvent volume. Upstream nodes are processed before downstream nodes.
    Reach,
    /// Fixed surface area / annual-mean climate; evaporation removes water only.
    Lake {
        area_m2: u64,
        annual_rain_mm: u32,
        annual_evaporation_mm: u32,
        capacity_liters: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterNode {
    pub id: u32,
    pub position: Point,
    pub downstream: Option<u32>,
    pub kind: WaterKind,
    pub stock: Stock,
    /// Finite boundary input per 365 days, not internal creation. Fractions
    /// are distributed by floor(annual * day / 365) differences.
    pub annual_input: Stock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandCell {
    pub id: u32,
    pub position: Point,
    pub stock: Stock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Release {
    Water(u32),
    Land(u32),
    Air,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emission {
    pub day: u64,
    pub facility_id: u64,
    pub port: String,
    pub position: Point,
    pub release: Release,
    pub stock: Stock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intake {
    pub city_id: u32,
    pub water_node: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryLedger {
    pub emissions: Stock,
    pub natural_inputs: Stock,
    pub water_exports: Stock,
    pub evaporated: Stock,
    pub air_exports: Stock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConservationAudit {
    pub initial: Stock,
    pub emissions: Stock,
    pub natural_inputs: Stock,
    pub present: Stock,
    pub exported: Stock,
    /// Formula-unit mass after summing phases; phase transfers do not react.
    pub balanced: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayForcing {
    pub day: u64,
    pub emissions: Vec<Emission>,
    /// Actual daily precipitation for plume scavenging (mm/day). Lake weather
    /// uses its own explicit annual-mean boundary budget.
    pub rain_mm_day: f64,
    /// Removed after mixing, evaporation and overflow; never exceeds stock.
    pub withdrawals_liters: BTreeMap<u32, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaterDay {
    pub id: u32,
    pub before_water: Micrograms,
    pub incoming_water: Micrograms,
    pub rain_water: Micrograms,
    pub evaporated_water: Micrograms,
    pub discharged: Stock,
    pub withdrawn: Stock,
    pub after_water: Micrograms,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayReport {
    pub day: u64,
    pub water: Vec<WaterDay>,
    pub city_indicators: Vec<CityIndicators>,
    pub unsupported: Vec<UnsupportedProcess>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnsupportedProcess {
    pub compartment: String,
    pub description: String,
}

/// Owns all environmental inventories. No camera, LOD, region visibility or
/// economic events are inputs. Save/restore through save_json/load_json only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    day: u64,
    nodes: BTreeMap<u32, WaterNode>,
    land: BTreeMap<u32, LandCell>,
    surfaces: Vec<Surface>,
    intakes: Vec<Intake>,
    air: AirModel,
    initial: Stock,
    ledger: BoundaryLedger,
    last_plumes: Vec<Plume>,
    world_grid: Option<WorldGrid>,
    #[serde(skip)]
    order: Vec<u32>,
}

impl Environment {
    pub fn new(
        day: u64,
        nodes: Vec<WaterNode>,
        land: Vec<LandCell>,
        surfaces: Vec<Surface>,
        intakes: Vec<Intake>,
        air: AirModel,
    ) -> Result<Self> {
        let mut node_map = BTreeMap::new();
        let mut land_map = BTreeMap::new();
        for node in nodes {
            ensure(
                node_map.insert(node.id, node).is_none(),
                "duplicate water node",
            )?;
        }
        for cell in land {
            ensure(
                land_map.insert(cell.id, cell).is_none(),
                "duplicate land cell",
            )?;
        }
        let mut state = Self {
            day,
            nodes: node_map,
            land: land_map,
            surfaces,
            intakes,
            air,
            initial: Stock::default(),
            ledger: BoundaryLedger::default(),
            last_plumes: Vec::new(),
            world_grid: None,
            order: Vec::new(),
        };
        state.intakes.sort_by_key(|i| i.city_id);
        state
            .surfaces
            .sort_by_key(|s| (s.target, s.position.x_m, s.position.z_m));
        state.initial = state.present()?;
        state.rebuild()?;
        state.validate()?;
        Ok(state)
    }
    /// Immediate conservative extraction before production. This is a transfer
    /// to a caller-owned parcel, recorded as water export in this subsystem.
    pub fn extract_water(&mut self, node: u32, liters: u64) -> Result<Stock> {
        let mut stock = self
            .nodes
            .get(&node)
            .ok_or_else(|| Error::Invalid("missing extraction node".into()))?
            .stock
            .clone();
        let parcel = stock.withdraw_water(u128::from(liters) * 1_000_000_000)?;
        let mut exported = self.ledger.water_exports.clone();
        exported.add(&parcel)?;
        self.nodes
            .get_mut(&node)
            .expect("checked extraction node")
            .stock = stock;
        self.ledger.water_exports = exported;
        Ok(parcel)
    }
    pub fn lake_node(&self) -> Option<u32> {
        self.nodes
            .values()
            .find(|n| matches!(n.kind, WaterKind::Lake { .. }))
            .map(|n| n.id)
    }
    pub fn day(&self) -> u64 {
        self.day
    }
    pub fn water_nodes(&self) -> &BTreeMap<u32, WaterNode> {
        &self.nodes
    }
    pub fn land_cells(&self) -> &BTreeMap<u32, LandCell> {
        &self.land
    }
    pub fn intakes(&self) -> &[Intake] {
        &self.intakes
    }
    pub fn ledger(&self) -> &BoundaryLedger {
        &self.ledger
    }
    pub fn air_model(&self) -> &AirModel {
        &self.air
    }
    pub fn last_plumes(&self) -> &[Plume] {
        &self.last_plumes
    }
    pub fn world_grid(&self) -> Option<&WorldGrid> {
        self.world_grid.as_ref()
    }

    fn rebuild(&mut self) -> Result<()> {
        let mut degrees: BTreeMap<u32, usize> = self.nodes.keys().map(|id| (*id, 0)).collect();
        for (id, node) in &self.nodes {
            ensure(*id == node.id, "water id mismatch")?;
            if let Some(next) = node.downstream {
                *degrees
                    .get_mut(&next)
                    .ok_or_else(|| Error::Invalid("missing downstream node".into()))? += 1;
            }
        }
        let mut ready: BTreeSet<u32> = degrees
            .iter()
            .filter_map(|(id, n)| (*n == 0).then_some(*id))
            .collect();
        self.order.clear();
        while let Some(id) = ready.pop_first() {
            self.order.push(id);
            if let Some(next) = self.nodes[&id].downstream {
                let n = degrees.get_mut(&next).expect("checked id");
                *n -= 1;
                if *n == 0 {
                    ready.insert(next);
                }
            }
        }
        ensure(
            self.order.len() == self.nodes.len(),
            "cyclic drainage network",
        )
    }
    fn present(&self) -> Result<Stock> {
        let mut result = Stock::default();
        for node in self.nodes.values() {
            result.add(&node.stock)?;
        }
        for cell in self.land.values() {
            result.add(&cell.stock)?;
        }
        Ok(result)
    }
    pub fn conservation_audit(&self) -> Result<ConservationAudit> {
        let present = self.present()?;
        let mut exported = self.ledger.water_exports.clone();
        exported.add(&self.ledger.evaporated)?;
        exported.add(&self.ledger.air_exports)?;
        let mut input = self.initial.clone();
        input.add(&self.ledger.emissions)?;
        input.add(&self.ledger.natural_inputs)?;
        let mut output = present.clone();
        output.add(&exported)?;
        Ok(ConservationAudit {
            balanced: by_formula(&input)? == by_formula(&output)?,
            initial: self.initial.clone(),
            emissions: self.ledger.emissions.clone(),
            natural_inputs: self.ledger.natural_inputs.clone(),
            present,
            exported,
        })
    }
    pub fn validate(&self) -> Result<()> {
        self.air.validate()?;
        if let Some(grid) = &self.world_grid {
            grid.validate(self)?;
        }
        ensure(
            !self.nodes.is_empty() && self.order.len() == self.nodes.len(),
            "empty/unbuilt drainage",
        )?;
        for node in self.nodes.values() {
            node.stock.validate()?;
            node.annual_input.validate()?;
            if let WaterKind::Lake {
                area_m2,
                annual_rain_mm,
                annual_evaporation_mm,
                capacity_liters,
            } = node.kind
            {
                ensure(
                    area_m2 > 0
                        && annual_rain_mm <= 100_000
                        && annual_evaporation_mm <= 100_000
                        && node.stock.water_mass().0 <= u128::from(capacity_liters) * 1_000_000_000,
                    "lake parameters/capacity",
                )?;
            }
        }
        for (id, cell) in &self.land {
            ensure(*id == cell.id, "land id mismatch")?;
            cell.stock.validate()?;
        }
        let mut targets = BTreeSet::new();
        for s in &self.surfaces {
            ensure(
                s.area_m2 > 0 && targets.insert((s.target, s.position.x_m, s.position.z_m)),
                "zero/duplicate surface",
            )?;
            self.check_target(s.target)?;
        }
        let mut city_ids = BTreeSet::new();
        for intake in &self.intakes {
            ensure(
                city_ids.insert(intake.city_id) && self.nodes.contains_key(&intake.water_node),
                "invalid intake",
            )?;
        }
        for p in &self.last_plumes {
            p.validate()?;
        }
        self.initial.validate()?;
        for s in [
            &self.ledger.emissions,
            &self.ledger.natural_inputs,
            &self.ledger.water_exports,
            &self.ledger.evaporated,
            &self.ledger.air_exports,
        ] {
            s.validate()?;
        }
        ensure(
            self.conservation_audit()?.balanced,
            "environment mass balance",
        )
    }
    fn check_target(&self, target: SurfaceTarget) -> Result<()> {
        ensure(
            match target {
                SurfaceTarget::Water(id) => self.nodes.contains_key(&id),
                SurfaceTarget::Land(id) => self.land.contains_key(&id),
            },
            "missing surface target",
        )
    }
    /// Atomic daily update. On invalid input, overflow or unavailable water,
    /// neither inventories nor date/diagnostics change.
    pub fn advance_day(&mut self, mut forcing: DayForcing) -> Result<DayReport> {
        ensure(
            self.day.checked_add(1).ok_or(Error::Overflow)? == forcing.day,
            "expected next day",
        )?;
        ensure(
            forcing.rain_mm_day.is_finite() && (0.0..=1000.0).contains(&forcing.rain_mm_day),
            "daily rain range",
        )?;
        forcing
            .emissions
            .sort_by(|a, b| (a.facility_id, &a.port).cmp(&(b.facility_id, &b.port)));
        let mut keys = BTreeSet::new();
        for e in &forcing.emissions {
            ensure(
                e.day == forcing.day
                    && !e.port.trim().is_empty()
                    && keys.insert((e.facility_id, e.port.clone())),
                "duplicate/undated emission port",
            )?;
            e.stock.validate()?;
            match e.release {
                Release::Water(id) => {
                    ensure(self.nodes.contains_key(&id), "missing water release")?
                }
                Release::Land(id) => ensure(self.land.contains_key(&id), "missing land release")?,
                Release::Air => ensure(
                    e.stock.entries().keys().all(|c| c.phase() == Phase::Gas),
                    "nongas air release",
                )?,
            }
        }
        ensure(
            forcing
                .withdrawals_liters
                .keys()
                .all(|id| self.nodes.contains_key(id)),
            "missing withdrawal node",
        )?;
        let mut next = self.clone();
        let report = next.advance_inner(forcing)?;
        ensure(next.conservation_audit()?.balanced, "daily conservation")?;
        *self = next;
        Ok(report)
    }
    fn advance_inner(&mut self, forcing: DayForcing) -> Result<DayReport> {
        let mut incoming: BTreeMap<u32, Stock> = BTreeMap::new();
        self.last_plumes.clear();
        for e in forcing.emissions {
            self.ledger.emissions.add(&e.stock)?;
            match e.release {
                Release::Water(id) => incoming.entry(id).or_default().add(&e.stock)?,
                Release::Land(id) => self
                    .land
                    .get_mut(&id)
                    .expect("checked land")
                    .stock
                    .add(&e.stock)?,
                Release::Air => {
                    let plume = Plume {
                        facility_id: e.facility_id,
                        source: e.position,
                        emitted: e.stock,
                        rain_mm_day: forcing.rain_mm_day,
                    };
                    let (deposits, exported) = self.air.deposit(&plume, &self.surfaces)?;
                    for (target, stock) in deposits {
                        match target {
                            SurfaceTarget::Water(id) => {
                                incoming.entry(id).or_default().add(&stock)?
                            }
                            SurfaceTarget::Land(id) => self
                                .land
                                .get_mut(&id)
                                .expect("checked land")
                                .stock
                                .add(&stock)?,
                        }
                    }
                    self.ledger.air_exports.add(&exported)?;
                    self.last_plumes.push(plume);
                }
            }
        }
        let mut water = Vec::new();
        for id in &self.order {
            let node = self.nodes.get_mut(id).expect("ordered id");
            let before_water = node.stock.water_mass();
            let natural = annual_slice(&node.annual_input, forcing.day)?;
            self.ledger.natural_inputs.add(&natural)?;
            let mut arrival = incoming.remove(id).unwrap_or_default();
            arrival.add(&natural)?;
            let incoming_water = arrival.water_mass();
            node.stock.add(&arrival)?;
            let mut rain_water = Micrograms(0);
            let mut evaporated_water = Micrograms(0);
            let discharge_water = match node.kind {
                WaterKind::Reach => incoming_water.0,
                WaterKind::Lake {
                    area_m2,
                    annual_rain_mm,
                    annual_evaporation_mm,
                    capacity_liters,
                } => {
                    let rain = annual_water_slice(area_m2, annual_rain_mm, forcing.day)?;
                    rain_water = rain.water_mass();
                    self.ledger.natural_inputs.add(&rain)?;
                    node.stock.add(&rain)?;
                    let potential =
                        annual_water_slice(area_m2, annual_evaporation_mm, forcing.day)?
                            .water_mass()
                            .0;
                    let actual = potential.min(node.stock.water_mass().0);
                    node.stock.remove(&Chemical::water(), actual)?;
                    self.ledger.evaporated.add_one(Chemical::water(), actual)?;
                    evaporated_water = Micrograms(actual);
                    node.stock
                        .water_mass()
                        .0
                        .saturating_sub(u128::from(capacity_liters) * 1_000_000_000)
                }
            };
            let discharged = node.stock.withdraw_water(discharge_water)?;
            if let Some(downstream) = node.downstream {
                incoming.entry(downstream).or_default().add(&discharged)?;
            } else {
                self.ledger.water_exports.add(&discharged)?;
            }
            let withdrawal = u128::from(forcing.withdrawals_liters.get(id).copied().unwrap_or(0))
                * 1_000_000_000;
            let withdrawn = node.stock.withdraw_water(withdrawal)?;
            self.ledger.water_exports.add(&withdrawn)?;
            water.push(WaterDay {
                id: *id,
                before_water,
                incoming_water,
                rain_water,
                evaporated_water,
                discharged,
                withdrawn,
                after_water: node.stock.water_mass(),
            });
        }
        ensure(incoming.is_empty(), "unrouted daily water")?;
        self.day = forcing.day;
        Ok(DayReport {
            day: self.day,
            water,
            city_indicators: self.city_indicators()?,
            unsupported: self.unsupported_processes(),
        })
    }
    pub fn unsupported_processes(&self) -> Vec<UnsupportedProcess> {
        let mut reports = Vec::new();
        for (name, stock) in self
            .nodes
            .values()
            .map(|n| (format!("water:{}", n.id), &n.stock))
            .chain(
                self.land
                    .values()
                    .map(|n| (format!("land:{}", n.id), &n.stock)),
            )
        {
            for c in stock.entries().keys() {
                if c.is("CaS") {
                    reports.push(UnsupportedProcess {compartment:name.clone(),description:"CaS hydrolysis / acid reaction and H2S generation are unmodelled; residue is retained, not inert or safe.".into()});
                }
                if c.is("SO2") {
                    reports.push(UnsupportedProcess {compartment:name.clone(),description:"SO2 dissolution equivalents retained; sulfite/bisulfite speciation, oxidation and acidity are unmodelled.".into()});
                }
            }
        }
        reports
    }
    pub fn save_json(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = serde_json::to_vec(&Save {
            version: 1,
            state: self.clone(),
        })
        .map_err(|e| Error::Invalid(e.to_string()))?;
        ensure(bytes.len() <= MAX_SAVE, "save too large")?;
        Ok(bytes)
    }
    pub fn load_json(bytes: &[u8]) -> Result<Self> {
        ensure(bytes.len() <= MAX_SAVE, "save too large")?;
        let mut save: Save =
            serde_json::from_slice(bytes).map_err(|e| Error::Invalid(e.to_string()))?;
        if save.version != 1 {
            return Err(Error::SaveVersion);
        }
        save.state.rebuild()?;
        save.state.validate()?;
        Ok(save.state)
    }
}
const MAX_SAVE: usize = 64 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    version: u32,
    state: Environment,
}

fn annual_slice(stock: &Stock, day: u64) -> Result<Stock> {
    let mut slice = Stock::default();
    // Calendar phase prevents large-day multiplication overflow.
    let phase = u128::from((day - 1) % 365);
    for (c, m) in stock.entries() {
        let amount = m.0.checked_mul(phase + 1).ok_or(Error::Overflow)? / 365
            - m.0.checked_mul(phase).ok_or(Error::Overflow)? / 365;
        slice.add_one(c.clone(), amount)?;
    }
    Ok(slice)
}
fn annual_water_slice(area: u64, mm: u32, day: u64) -> Result<Stock> {
    let mut annual = Stock::default();
    annual.add_one(
        Chemical::water(),
        u128::from(area) * u128::from(mm) * 1_000_000_000,
    )?;
    annual_slice(&annual, day)
}
fn by_formula(stock: &Stock) -> Result<BTreeMap<String, u128>> {
    let mut map = BTreeMap::new();
    for (c, m) in stock.entries() {
        let value = map.entry(c.formula().to_owned()).or_insert(0_u128);
        *value = value.checked_add(m.0).ok_or(Error::Overflow)?;
    }
    Ok(map)
}
