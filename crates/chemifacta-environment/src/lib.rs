//! Daily conservative transport, independent of display and economics.
//! Model assumptions, references and coupling contract: docs/environment/M13.md.
#![forbid(unsafe_code)]

mod air;
mod indicators;
mod material;
mod process;
mod radon;
mod save;
mod shared;
mod world;

pub use air::*;
pub use indicators::*;
pub use material::*;
pub use radon::*;
pub use world::{HardWater, TownWater, WorldGrid};

use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct WaterMeta {
    id: u32,
    position: Point,
    downstream: Option<u32>,
    kind: WaterKind,
    annual_input: Stock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LandMeta {
    id: u32,
    position: Point,
}

/// Derived topology and interned annual inputs, rebuilt on validated loading.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Routing {
    dense_slots: Vec<u32>,
    slots: BTreeMap<u32, usize>,
    by_id_slots: Vec<usize>,
    meta: Vec<WaterMeta>,
    downstream: Vec<Option<usize>>,
    land_dense_slots: Vec<u32>,
    land_slots: BTreeMap<u32, usize>,
    land_meta: Vec<LandMeta>,
    annual_classes: Vec<Stock>,
    annual_water: Vec<u128>,
    annual_class: Vec<usize>,
    annual_counts: Vec<usize>,
    /// Holdup water (µg) of each reach slot (BAL3): one day of the natural
    /// water of its catchment, summed through upstream reaches (0 for lakes).
    /// This is exactly the initial holdup `from_region` gives every reach.
    holdups: Vec<u128>,
    /// Lake node ids in id order (node kinds never change after construction).
    lakes: Vec<u32>,
}

/// Lazy BTreeMap view for legacy `water_nodes()` / `land_cells()` callers; rebuilt only on demand.
#[derive(Debug)]
struct LazyMapCache<T>(OnceLock<BTreeMap<u32, T>>);
impl<T> Default for LazyMapCache<T> {
    fn default() -> Self {
        Self(OnceLock::new())
    }
}
impl<T> Clone for LazyMapCache<T> {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl<T> PartialEq for LazyMapCache<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Owns all environmental inventories. No camera, LOD, region visibility or
/// economic events are inputs. Save/restore through save_json/load_json only.
#[derive(Debug, Clone)]
pub struct Environment {
    day: u64,
    stocks: Arc<Vec<Stock>>,
    land_stocks: Arc<Vec<Stock>>,
    surfaces: Arc<Vec<Surface>>,
    intakes: Arc<Vec<Intake>>,
    air: AirModel,
    initial: Stock,
    ledger: BoundaryLedger,
    last_plumes: Vec<Plume>,
    radon: RadonLedger,
    last_radon: Vec<RadonEmission>,
    world_grid: Option<WorldGrid>,
    order: Arc<Vec<u32>>,
    routing: Arc<Routing>,
    audit: AuditCache,
    deposits: DepositCache,
    nodes_cache: LazyMapCache<WaterNode>,
    land_cache: LazyMapCache<LandCell>,
}

impl PartialEq for Environment {
    fn eq(&self, other: &Self) -> bool {
        self.day == other.day
            && self.stocks == other.stocks
            && self.routing.meta == other.routing.meta
            && self.land_stocks == other.land_stocks
            && self.routing.land_meta == other.routing.land_meta
            && self.surfaces == other.surfaces
            && self.intakes == other.intakes
            && self.air == other.air
            && self.initial == other.initial
            && self.ledger == other.ledger
            && self.last_plumes == other.last_plumes
            && self.radon == other.radon
            && self.last_radon == other.last_radon
            && self.world_grid == other.world_grid
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvironmentWire {
    day: u64,
    #[serde(with = "shared")]
    nodes: Arc<BTreeMap<u32, WaterNode>>,
    #[serde(with = "shared")]
    land: Arc<BTreeMap<u32, LandCell>>,
    #[serde(with = "shared")]
    surfaces: Arc<Vec<Surface>>,
    #[serde(with = "shared")]
    intakes: Arc<Vec<Intake>>,
    air: AirModel,
    initial: Stock,
    ledger: BoundaryLedger,
    last_plumes: Vec<Plume>,
    #[serde(default, skip_serializing_if = "RadonLedger::is_empty")]
    radon: RadonLedger,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    last_radon: Vec<RadonEmission>,
    world_grid: Option<WorldGrid>,
}

impl Serialize for Environment {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut nodes = BTreeMap::new();
        for &slot in &self.routing.by_id_slots {
            let m = &self.routing.meta[slot];
            nodes.insert(
                m.id,
                WaterNode {
                    id: m.id,
                    position: m.position,
                    downstream: m.downstream,
                    kind: m.kind.clone(),
                    stock: self.stocks[slot].clone(),
                    annual_input: m.annual_input.clone(),
                },
            );
        }
        let mut land = BTreeMap::new();
        for (slot, m) in self.routing.land_meta.iter().enumerate() {
            land.insert(
                m.id,
                LandCell {
                    id: m.id,
                    position: m.position,
                    stock: self.land_stocks[slot].clone(),
                },
            );
        }
        EnvironmentWire {
            day: self.day,
            nodes: Arc::new(nodes),
            land: Arc::new(land),
            surfaces: self.surfaces.clone(),
            intakes: self.intakes.clone(),
            air: self.air.clone(),
            initial: self.initial.clone(),
            ledger: self.ledger.clone(),
            last_plumes: self.last_plumes.clone(),
            radon: self.radon.clone(),
            last_radon: self.last_radon.clone(),
            world_grid: self.world_grid.clone(),
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Environment {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let w = EnvironmentWire::deserialize(d)?;
        let radon = (w.radon, w.last_radon);
        let mut state = Self::from_parts(
            w.day,
            Arc::unwrap_or_clone(w.nodes),
            Arc::unwrap_or_clone(w.land),
            w.surfaces,
            w.intakes,
            w.air,
            w.initial,
            w.ledger,
            w.last_plumes,
            w.world_grid,
        )
        .map_err(serde::de::Error::custom)?;
        state
            .set_radon(radon.0, radon.1)
            .map_err(serde::de::Error::custom)?;
        Ok(state)
    }
}

/// Air deposition of yesterday's plumes (W4). `AirModel::deposit` is a pure
/// function of the plume's source, emitted stock and daily rain, the air model
/// and the surfaces, and the latter two never change after construction. A
/// steadily running factory emits the same plume every day, so its deposits
/// are reused when all three plume inputs are exactly equal. Derived only:
/// not saved, not part of equality, and holds only the plumes of the last day.
#[derive(Debug, Clone, Default)]
struct DepositCache(Arc<Vec<DepositMemo>>);
impl PartialEq for DepositCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
#[derive(Debug)]
struct DepositMemo {
    source: Point,
    emitted: Stock,
    rain_bits: u64,
    deposits: Vec<(SurfaceTarget, Stock)>,
    exported: Stock,
}

/// The conservation audit of the current inventories, kept until the next
/// mutation (W4). Derived only: every mutating method clears it, so a cached
/// audit is always the audit of exactly this state; it is not saved and does
/// not take part in equality.
#[derive(Debug, Clone, Default)]
struct AuditCache(Option<Arc<ConservationAudit>>);
impl PartialEq for AuditCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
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
        let mut state = Self::from_parts(
            day,
            node_map,
            land_map,
            Arc::new(surfaces),
            Arc::new(intakes),
            air,
            Stock::default(),
            BoundaryLedger::default(),
            Vec::new(),
            None,
        )?;
        Arc::make_mut(&mut state.intakes).sort_by_key(|i| i.city_id);
        Arc::make_mut(&mut state.surfaces)
            .sort_by_key(|s| (s.target, s.position.x_m, s.position.z_m));
        state.initial = state.present()?;
        state.validate()?;
        Ok(state)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_parts(
        day: u64,
        node_map: BTreeMap<u32, WaterNode>,
        land_map: BTreeMap<u32, LandCell>,
        surfaces: Arc<Vec<Surface>>,
        intakes: Arc<Vec<Intake>>,
        air: AirModel,
        initial: Stock,
        ledger: BoundaryLedger,
        last_plumes: Vec<Plume>,
        world_grid: Option<WorldGrid>,
    ) -> Result<Self> {
        let mut state = Self {
            day,
            stocks: Arc::default(),
            land_stocks: Arc::default(),
            surfaces,
            intakes,
            air,
            initial,
            ledger,
            last_plumes,
            radon: RadonLedger::default(),
            last_radon: Vec::new(),
            world_grid,
            order: Arc::default(),
            routing: Arc::default(),
            audit: AuditCache::default(),
            deposits: DepositCache::default(),
            nodes_cache: LazyMapCache::default(),
            land_cache: LazyMapCache::default(),
        };
        state.rebuild_from_map(node_map, land_map)?;
        Ok(state)
    }
    #[inline]
    fn slot_of(&self, id: u32) -> Option<usize> {
        if let Some(&s) = self.routing.dense_slots.get(id as usize) {
            return (s != u32::MAX).then_some(s as usize);
        }
        self.routing.slots.get(&id).copied()
    }
    #[inline]
    fn land_slot_of(&self, id: u32) -> Option<usize> {
        if let Some(&s) = self.routing.land_dense_slots.get(id as usize) {
            return (s != u32::MAX).then_some(s as usize);
        }
        self.routing.land_slots.get(&id).copied()
    }
    #[inline]
    pub fn contains_land_cell(&self, id: u32) -> bool {
        self.land_slot_of(id).is_some()
    }
    #[inline]
    pub fn water_node_stock(&self, id: u32) -> Option<&Stock> {
        let slot = self.slot_of(id)?;
        Some(&self.stocks[slot])
    }
    #[inline]
    pub fn water_node_kind(&self, id: u32) -> Option<&WaterKind> {
        let slot = self.slot_of(id)?;
        Some(&self.routing.meta[slot].kind)
    }
    #[inline]
    pub fn water_node_position(&self, id: u32) -> Option<Point> {
        let slot = self.slot_of(id)?;
        Some(self.routing.meta[slot].position)
    }
    #[inline]
    pub fn water_node_downstream(&self, id: u32) -> Option<Option<u32>> {
        let slot = self.slot_of(id)?;
        Some(self.routing.meta[slot].downstream)
    }
    /// How many water nodes there are (`water_nodes().len()`, without building the map).
    #[inline]
    pub fn water_node_count(&self) -> usize {
        self.routing.by_id_slots.len()
    }
    #[inline]
    pub fn contains_water_node(&self, id: u32) -> bool {
        self.slot_of(id).is_some()
    }
    #[inline]
    pub fn water_node_len(&self) -> usize {
        self.stocks.len()
    }
    /// Holdup water (µg) a reach keeps (BAL3): one day of the natural water of
    /// its catchment. A reach below it (after withdrawals) restores it from
    /// its arriving water before the rest flows on. None for a lake or an
    /// unknown node.
    pub fn reach_holdup(&self, node: u32) -> Option<Micrograms> {
        let slot = self.slot_of(node)?;
        matches!(self.routing.meta[slot].kind, WaterKind::Reach)
            .then(|| Micrograms(self.routing.holdups[slot]))
    }

    /// Minimum daily water flow (µg/day) in a reach across the seasonal cycle
    /// (BAL7b B1). Catchment runoff is currently uniform over the year (`BAL3`),
    /// so this equals `reach_holdup`; when seasonal curves are introduced later,
    /// dry-season minimum flow will be exposed here for intake checks.
    pub fn reach_min_daily_flow(&self, node: u32) -> Option<Micrograms> {
        self.reach_holdup(node)
    }
    /// Sum of minimum daily flows (µg/day) of all reaches draining directly into `target`.
    pub fn tributary_min_daily_flow(&self, target: u32) -> Result<Micrograms> {
        let target_slot = self
            .slot_of(target)
            .ok_or_else(|| Error::Invalid("missing water node".into()))?;
        let mut total = 0u128;
        for (slot, meta) in self.routing.meta.iter().enumerate() {
            if self.routing.downstream[slot] == Some(target_slot)
                && matches!(meta.kind, WaterKind::Reach)
            {
                total = total
                    .checked_add(self.routing.holdups[slot])
                    .ok_or(Error::Overflow)?;
            }
        }
        Ok(Micrograms(total))
    }
    /// Water (µg) that the daily update `day` with these `emissions` routes
    /// into `node` (BAL3): water released into the network that reaches it
    /// and the discharge of every upstream reach after restoring its holdup,
    /// not the node's own natural input. Uses the current inventories, so it
    /// previews the next update. Every node upstream of `node` must be a
    /// reach (a lake's overflow is not previewed).
    pub fn arriving_water(
        &self,
        node: u32,
        day: u64,
        emissions: &[Emission],
    ) -> Result<Micrograms> {
        let target = self
            .slot_of(node)
            .ok_or_else(|| Error::Invalid("missing arrival node".into()))?;
        let mut incoming = vec![0u128; self.order.len()];
        // Slots downstream of a lake, whose arrival this preview cannot give.
        let mut unknown = vec![false; self.order.len()];
        for e in emissions {
            if let Release::Water(id) = e.release {
                let slot = self
                    .slot_of(id)
                    .ok_or_else(|| Error::Invalid("missing water release".into()))?;
                incoming[slot] = incoming[slot]
                    .checked_add(e.stock.water_mass().0)
                    .ok_or(Error::Overflow)?;
            }
        }
        let phase = u128::from((day.max(1) - 1) % 365);
        for (slot, meta) in self.routing.meta.iter().enumerate() {
            if slot == target {
                ensure(!unknown[slot], "arrival below a lake")?;
                return Ok(Micrograms(incoming[slot]));
            }
            let Some(next) = self.routing.downstream[slot] else {
                continue;
            };
            if !matches!(meta.kind, WaterKind::Reach) {
                unknown[next] = true;
                continue;
            }
            unknown[next] |= unknown[slot];
            let annual = meta.annual_input.water_mass().0;
            let natural = annual.checked_mul(phase + 1).ok_or(Error::Overflow)? / 365
                - annual.checked_mul(phase).ok_or(Error::Overflow)? / 365;
            let arrival = incoming[slot].checked_add(natural).ok_or(Error::Overflow)?;
            let deficit =
                self.routing.holdups[slot].saturating_sub(self.stocks[slot].water_mass().0);
            incoming[next] = incoming[next]
                .checked_add(arrival - deficit.min(arrival))
                .ok_or(Error::Overflow)?;
        }
        Err(Error::Invalid("missing arrival node".into()))
    }
    /// Immediate conservative extraction before production. This is a transfer
    /// to a caller-owned parcel, recorded as water export in this subsystem.
    pub fn extract_water(&mut self, node: u32, liters: u64) -> Result<Stock> {
        let slot = self
            .slot_of(node)
            .ok_or_else(|| Error::Invalid("missing extraction node".into()))?;
        let mut stock = self.stocks[slot].clone();
        let parcel = stock.withdraw_water(u128::from(liters) * 1_000_000_000)?;
        let mut exported = self.ledger.water_exports.clone();
        exported.add(&parcel)?;
        self.audit = AuditCache::default();
        self.nodes_cache = LazyMapCache::default();
        Arc::make_mut(&mut self.stocks)[slot] = stock;
        self.ledger.water_exports = exported;
        Ok(parcel)
    }
    /// SALT1b-2: immediate conservative extraction of exactly `parcel` (each
    /// chemical at most what the node holds) before production: a lake's
    /// drawable liquor when its crust stays (docs/process/SALT1b.md). Like
    /// `extract_water`, a transfer to a caller-owned parcel recorded as water
    /// export in this subsystem.
    pub fn extract_parcel(&mut self, node: u32, parcel: &Stock) -> Result<Stock> {
        let slot = self
            .slot_of(node)
            .ok_or_else(|| Error::Invalid("missing extraction node".into()))?;
        let mut stock = self.stocks[slot].clone();
        for (c, m) in parcel.entries() {
            if m.0 > stock.mass(c).0 {
                return Err(Error::Invalid("parcel withdrawal exceeds stock".into()));
            }
            stock.remove(c, m.0)?;
        }
        let mut exported = self.ledger.water_exports.clone();
        exported.add(parcel)?;
        self.audit = AuditCache::default();
        self.nodes_cache = LazyMapCache::default();
        Arc::make_mut(&mut self.stocks)[slot] = stock;
        self.ledger.water_exports = exported;
        Ok(parcel.clone())
    }
    pub fn lake_node(&self) -> Option<u32> {
        if self.order.len() == self.stocks.len() && !self.stocks.is_empty() {
            return self.routing.lakes.first().copied();
        }
        None
    }
    pub fn day(&self) -> u64 {
        self.day
    }
    pub fn water_nodes(&self) -> &BTreeMap<u32, WaterNode> {
        self.nodes_cache.0.get_or_init(|| {
            let mut map = BTreeMap::new();
            for &slot in &self.routing.by_id_slots {
                let m = &self.routing.meta[slot];
                map.insert(
                    m.id,
                    WaterNode {
                        id: m.id,
                        position: m.position,
                        downstream: m.downstream,
                        kind: m.kind.clone(),
                        stock: self.stocks[slot].clone(),
                        annual_input: m.annual_input.clone(),
                    },
                );
            }
            map
        })
    }
    pub fn land_cells(&self) -> &BTreeMap<u32, LandCell> {
        self.land_cache.0.get_or_init(|| {
            let mut map = BTreeMap::new();
            for (slot, m) in self.routing.land_meta.iter().enumerate() {
                map.insert(
                    m.id,
                    LandCell {
                        id: m.id,
                        position: m.position,
                        stock: self.land_stocks[slot].clone(),
                    },
                );
            }
            map
        })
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
    /// ENV2: the radon the region has received, in atoms.
    pub fn radon_ledger(&self) -> &RadonLedger {
        &self.radon
    }
    /// ENV2: the last day's radon sources.
    pub fn last_radon(&self) -> &[RadonEmission] {
        &self.last_radon
    }
    /// ENV2: radon in the air at the ground of `receptor`, Bq/m³ (a daily-rate
    /// diagnostic of the last day's sources; None: no source in range).
    pub fn radon_ground_bq_m3(&self, receptor: Point) -> Result<Option<f64>> {
        self.air.radon_ground_bq_m3(&self.last_radon, receptor)
    }
    /// ENV2: the radon of the day just advanced (`day` is the environment's
    /// day). Each source is split into the atoms that decay within the range
    /// and those that leave; the ledger stays balanced. Nothing changes on an
    /// error.
    pub fn receive_radon(&mut self, day: u64, mut radon: Vec<RadonEmission>) -> Result<()> {
        ensure(day == self.day, "radon of another day")?;
        radon.sort_by(|a, b| (a.facility_id, &a.port).cmp(&(b.facility_id, &b.port)));
        let mut keys = BTreeSet::new();
        let mut ledger = self.radon.clone();
        for r in &radon {
            ensure(
                r.day == day
                    && !r.port.trim().is_empty()
                    && r.atoms > 0
                    && keys.insert((r.facility_id, r.port.clone())),
                "duplicate/undated/empty radon emission",
            )?;
            let (decayed, exported) = self.air.radon_split(r.atoms)?;
            ledger.received = ledger
                .received
                .checked_add(r.atoms)
                .ok_or(Error::Overflow)?;
            ledger.decayed = ledger.decayed.checked_add(decayed).ok_or(Error::Overflow)?;
            ledger.exported = ledger
                .exported
                .checked_add(exported)
                .ok_or(Error::Overflow)?;
        }
        ensure(
            self.last_radon.is_empty(),
            "radon of this day already received",
        )?;
        self.radon = ledger;
        self.last_radon = radon;
        Ok(())
    }
    pub(crate) fn set_radon(
        &mut self,
        ledger: RadonLedger,
        last: Vec<RadonEmission>,
    ) -> Result<()> {
        ensure(ledger.balanced(), "radon ledger balance")?;
        self.radon = ledger;
        self.last_radon = last;
        Ok(())
    }
    pub fn world_grid(&self) -> Option<&WorldGrid> {
        self.world_grid.as_ref()
    }

    fn rebuild_from_map(
        &mut self,
        mut node_map: BTreeMap<u32, WaterNode>,
        land_map: BTreeMap<u32, LandCell>,
    ) -> Result<()> {
        let mut degrees: BTreeMap<u32, usize> = node_map.keys().map(|id| (*id, 0)).collect();
        for (id, node) in &node_map {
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
        let mut order = Vec::with_capacity(node_map.len());
        while let Some(id) = ready.pop_first() {
            order.push(id);
            if let Some(next) = node_map[&id].downstream {
                let n = degrees.get_mut(&next).expect("checked id");
                *n -= 1;
                if *n == 0 {
                    ready.insert(next);
                }
            }
        }
        ensure(order.len() == node_map.len(), "cyclic drainage network")?;
        let lakes = node_map
            .values()
            .filter(|n| matches!(n.kind, WaterKind::Lake { .. }))
            .map(|n| n.id)
            .collect();
        let max_id = node_map.keys().next_back().copied().unwrap_or(0) as usize;
        let dense_slots =
            if !node_map.is_empty() && max_id <= node_map.len().saturating_mul(2) + 1024 {
                let mut d = vec![u32::MAX; max_id + 1];
                for (i, &id) in order.iter().enumerate() {
                    d[id as usize] = i as u32;
                }
                d
            } else {
                Vec::new()
            };
        let slots: BTreeMap<u32, usize> =
            order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let by_id_slots: Vec<usize> = slots.values().copied().collect();
        let mut land_meta = Vec::with_capacity(land_map.len());
        let mut land_stocks = Vec::with_capacity(land_map.len());
        let mut land_slots = BTreeMap::new();
        for (id, cell) in land_map {
            ensure(id == cell.id, "land id mismatch")?;
            land_slots.insert(id, land_meta.len());
            land_meta.push(LandMeta {
                id: cell.id,
                position: cell.position,
            });
            land_stocks.push(cell.stock);
        }
        let max_land_id = land_meta.last().map(|m| m.id as usize).unwrap_or(0);
        let land_dense_slots =
            if !land_meta.is_empty() && max_land_id <= land_meta.len().saturating_mul(2) + 1024 {
                let mut d = vec![u32::MAX; max_land_id + 1];
                for (i, m) in land_meta.iter().enumerate() {
                    d[m.id as usize] = i as u32;
                }
                d
            } else {
                Vec::new()
            };
        let mut routing = Routing {
            dense_slots,
            slots,
            by_id_slots,
            land_dense_slots,
            land_slots,
            land_meta,
            lakes,
            ..Routing::default()
        };
        #[allow(clippy::mutable_key_type)]
        let mut classes = BTreeMap::new();
        let mut stocks = Vec::with_capacity(order.len());
        routing.meta.reserve(order.len());
        for &id in &order {
            let node = node_map.remove(&id).expect("ordered id");
            routing
                .downstream
                .push(node.downstream.map(|d| routing.slots[&d]));
            let next = classes.len();
            let class = *classes.entry(node.annual_input.clone()).or_insert(next);
            if class == routing.annual_classes.len() {
                routing.annual_water.push(node.annual_input.water_mass().0);
                routing.annual_classes.push(node.annual_input.clone());
                routing.annual_counts.push(0);
            }
            routing.annual_class.push(class);
            routing.annual_counts[class] += 1;
            routing.meta.push(WaterMeta {
                id: node.id,
                position: node.position,
                downstream: node.downstream,
                kind: node.kind,
                annual_input: node.annual_input,
            });
            stocks.push(node.stock);
        }
        // Reach holdups: natural annual water accumulated downstream through
        // reaches only (a lake starts its own account), one day of it.
        let mut natural = vec![0u128; order.len()];
        routing.holdups = vec![0; order.len()];
        for slot in 0..order.len() {
            if !matches!(routing.meta[slot].kind, WaterKind::Reach) {
                continue;
            }
            natural[slot] =
                natural[slot].saturating_add(routing.meta[slot].annual_input.water_mass().0);
            routing.holdups[slot] = natural[slot] / 365;
            if let Some(next) = routing.downstream[slot]
                && matches!(routing.meta[next].kind, WaterKind::Reach)
            {
                natural[next] = natural[next].saturating_add(natural[slot]);
            }
        }
        self.order = Arc::new(order);
        self.routing = Arc::new(routing);
        self.stocks = Arc::new(stocks);
        self.land_stocks = Arc::new(land_stocks);
        self.nodes_cache = LazyMapCache::default();
        self.land_cache = LazyMapCache::default();
        Ok(())
    }
    fn rebuild(&mut self) -> Result<()> {
        let mut node_map = BTreeMap::new();
        for slot in 0..self.routing.meta.len() {
            let m = &self.routing.meta[slot];
            node_map.insert(
                m.id,
                WaterNode {
                    id: m.id,
                    position: m.position,
                    downstream: m.downstream,
                    kind: m.kind.clone(),
                    stock: self.stocks[slot].clone(),
                    annual_input: m.annual_input.clone(),
                },
            );
        }
        let mut land_map = BTreeMap::new();
        for (slot, m) in self.routing.land_meta.iter().enumerate() {
            land_map.insert(
                m.id,
                LandCell {
                    id: m.id,
                    position: m.position,
                    stock: self.land_stocks[slot].clone(),
                },
            );
        }
        self.rebuild_from_map(node_map, land_map)
    }
    fn present(&self) -> Result<Stock> {
        Stock::sum(
            self.stocks.iter().chain(
                self.land_stocks
                    .iter()
                    .filter(|s| !s.items_slice().is_empty()),
            ),
        )
    }
    /// Full audit of every water node and land cell against the boundary
    /// ledger. After a daily update the audit computed during that update is
    /// returned (the same values: it summed the same final inventories).
    pub fn conservation_audit(&self) -> Result<ConservationAudit> {
        if let Some(audit) = &self.audit.0 {
            return Ok(audit.as_ref().clone());
        }
        self.audit_of(self.present()?)
    }
    /// The audit recomputed from every compartment, ignoring the cache.
    pub fn full_conservation_audit(&self) -> Result<ConservationAudit> {
        self.audit_of(self.present()?)
    }
    fn audit_of(&self, present: Stock) -> Result<ConservationAudit> {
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
        ensure(self.radon.balanced(), "radon ledger balance")?;
        if let Some(grid) = &self.world_grid {
            grid.validate(self)?;
        }
        ensure(
            !self.stocks.is_empty() && self.order.len() == self.stocks.len(),
            "empty/unbuilt drainage",
        )?;
        for (slot, meta) in self.routing.meta.iter().enumerate() {
            let stock = &self.stocks[slot];
            stock.validate()?;
            meta.annual_input.validate()?;
            if let WaterKind::Lake {
                area_m2,
                annual_rain_mm,
                annual_evaporation_mm,
                capacity_liters,
            } = meta.kind
            {
                ensure(
                    area_m2 > 0
                        && annual_rain_mm <= 100_000
                        && annual_evaporation_mm <= 100_000
                        && stock.water_mass().0 <= u128::from(capacity_liters) * 1_000_000_000,
                    "lake parameters/capacity",
                )?;
            }
        }
        ensure(
            self.land_stocks.len() == self.routing.land_meta.len(),
            "land length mismatch",
        )?;
        for (slot, (m, stock)) in self
            .routing
            .land_meta
            .iter()
            .zip(self.land_stocks.iter())
            .enumerate()
        {
            ensure(self.land_slot_of(m.id) == Some(slot), "land id mismatch")?;
            stock.validate()?;
        }
        let mut targets = BTreeSet::new();
        for s in self.surfaces.iter() {
            ensure(
                s.area_m2 > 0 && targets.insert((s.target, s.position.x_m, s.position.z_m)),
                "zero/duplicate surface",
            )?;
            self.check_target(s.target)?;
        }
        let mut city_ids = BTreeSet::new();
        for intake in self.intakes.iter() {
            ensure(
                city_ids.insert(intake.city_id) && self.contains_water_node(intake.water_node),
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
            self.full_conservation_audit()?.balanced,
            "environment mass balance",
        )
    }
    fn check_target(&self, target: SurfaceTarget) -> Result<()> {
        ensure(
            match target {
                SurfaceTarget::Water(id) => self.contains_water_node(id),
                SurfaceTarget::Land(id) => self.contains_land_cell(id),
            },
            "missing surface target",
        )
    }
    fn validate_forcing(&self, forcing: &mut DayForcing) -> Result<()> {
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
                    ensure(self.contains_water_node(id), "missing water release")?
                }
                Release::Land(id) => ensure(self.contains_land_cell(id), "missing land release")?,
                Release::Air => ensure(e.stock.all_gas(), "nongas air release")?,
            }
        }
        ensure(
            forcing
                .withdrawals_liters
                .keys()
                .all(|&id| self.contains_water_node(id)),
            "missing withdrawal node",
        )?;
        Ok(())
    }
    /// Atomic daily update. On invalid input, overflow or unavailable water,
    /// neither inventories nor date/diagnostics change.
    pub fn advance_day(&mut self, mut forcing: DayForcing) -> Result<DayReport> {
        self.validate_forcing(&mut forcing)?;
        let mut next = self.clone();
        let report = next.advance_day_validated(forcing)?;
        *self = next;
        Ok(report)
    }
    /// In-place daily update for callers (`RegionalIndustry::stage_environment`)
    /// that already work on a day copy and discard it on error.
    pub fn advance_day_in_place(&mut self, mut forcing: DayForcing) -> Result<DayReport> {
        self.validate_forcing(&mut forcing)?;
        self.advance_day_validated(forcing)
    }
    fn advance_day_validated(&mut self, forcing: DayForcing) -> Result<DayReport> {
        let (report, present) = self.advance_inner(forcing)?;
        let audit = self.audit_of(present?)?;
        debug_assert_eq!(audit, self.full_conservation_audit()?);
        ensure(audit.balanced, "daily conservation")?;
        self.audit = AuditCache(Some(Arc::new(audit)));
        Ok(report)
    }
    /// The daily update and, separately, the exact sum of all final water and
    /// land inventories (its error, if any, ranks after every update error,
    /// as the audit that follows the update in the original order).
    fn advance_inner(&mut self, forcing: DayForcing) -> Result<(DayReport, Result<Stock>)> {
        self.audit = AuditCache::default();
        self.nodes_cache = LazyMapCache::default();
        self.land_cache = LazyMapCache::default();
        let previous_deposits = std::mem::take(&mut self.deposits).0;
        let mut deposits_today: Vec<DepositMemo> = Vec::new();
        let mut incoming = vec![Stock::default(); self.order.len()];
        self.last_plumes.clear();
        self.last_radon.clear();
        for e in forcing.emissions {
            self.ledger.emissions.add(&e.stock)?;
            match e.release {
                Release::Water(id) => {
                    incoming[self.slot_of(id).expect("checked id")].add(&e.stock)?
                }
                Release::Land(id) => {
                    let slot = self.land_slot_of(id).expect("checked land");
                    Arc::make_mut(&mut self.land_stocks)[slot].add(&e.stock)?;
                }
                Release::Air => {
                    let plume = Plume {
                        facility_id: e.facility_id,
                        source: e.position,
                        emitted: e.stock,
                        rain_mm_day: forcing.rain_mm_day,
                    };
                    let rain_bits = plume.rain_mm_day.to_bits();
                    let same = |m: &&DepositMemo| {
                        m.source == plume.source
                            && m.rain_bits == rain_bits
                            && m.emitted == plume.emitted
                    };
                    let known = deposits_today
                        .iter()
                        .chain(previous_deposits.iter())
                        .find(same)
                        .map(|m| (m.deposits.clone(), m.exported.clone()));
                    let (deposits, exported) = match known {
                        Some(result) => result,
                        None => self.air.deposit(&plume, &self.surfaces)?,
                    };
                    if !deposits_today.iter().any(|m| same(&m)) {
                        deposits_today.push(DepositMemo {
                            source: plume.source,
                            emitted: plume.emitted.clone(),
                            rain_bits,
                            deposits: deposits.clone(),
                            exported: exported.clone(),
                        });
                    }
                    for (target, stock) in deposits {
                        match target {
                            SurfaceTarget::Water(id) => {
                                incoming[self.slot_of(id).expect("checked id")].add(&stock)?
                            }
                            SurfaceTarget::Land(id) => {
                                let slot = self.land_slot_of(id).expect("checked land");
                                Arc::make_mut(&mut self.land_stocks)[slot].add(&stock)?;
                            }
                        }
                    }
                    self.ledger.air_exports.add(&exported)?;
                    self.last_plumes.push(plume);
                }
            }
        }
        // All terms are nonnegative integers. Summing an identical natural
        // parcel N times is exactly checked multiplication/addition, including
        // overflow rejection, rather than N mutations of the ledger.
        let annual: Vec<_> = self
            .routing
            .annual_classes
            .iter()
            .map(|stock| annual_slice(stock, forcing.day))
            .collect();
        let aggregate = (|| -> Result<Stock> {
            let mut input = self.ledger.natural_inputs.clone();
            for (natural, count) in annual.iter().zip(&self.routing.annual_counts) {
                input.add_scaled(natural.as_ref().map_err(Clone::clone)?, *count)?;
            }
            // Check lake rain too: only take the fast path when every prefix
            // of the original positive ledger additions is known to fit.
            let mut including_rain = input.clone();
            for &lake_id in &self.routing.lakes {
                let slot = self.slot_of(lake_id).expect("checked lake");
                if let WaterKind::Lake {
                    area_m2,
                    annual_rain_mm,
                    ..
                } = self.routing.meta[slot].kind
                {
                    including_rain.add(&annual_water_slice(
                        area_m2,
                        annual_rain_mm,
                        forcing.day,
                    )?)?;
                }
            }
            Ok(input)
        })()
        .ok();
        let aggregated = aggregate.is_some();
        if let Some(input) = aggregate {
            self.ledger.natural_inputs = input;
        }
        let n_nodes = self.stocks.len();
        let mut water = Vec::with_capacity(n_nodes);
        let mut reach_mixes = MixCache::with_capacity(n_nodes);
        let mut present = StockSum::default();
        let mut present_error = None;
        let mut flagged = Vec::new();
        let routing = self.routing.clone();
        let has_withdrawals = !forcing.withdrawals_liters.is_empty();
        let stocks = Arc::make_mut(&mut self.stocks);
        for (slot, stock) in stocks.iter_mut().enumerate() {
            let node_meta = &routing.meta[slot];
            let id = node_meta.id;
            let before_water = stock.water_mass();
            let class = routing.annual_class[slot];
            let natural = annual[class].as_ref().map_err(Clone::clone)?;
            if !aggregated {
                self.ledger.natural_inputs.add(natural)?;
            }
            let upstream = std::mem::take(&mut incoming[slot]);
            let incoming_water;
            let mut rain_water = Micrograms(0);
            let mut evaporated_water = Micrograms(0);
            let mut known_after_water = None;
            let discharged = match node_meta.kind {
                WaterKind::Reach => {
                    let deficit = routing.holdups[slot].saturating_sub(before_water.0);
                    match reach_mixes.get(stock, &upstream, class, deficit) {
                        Ok(hit) => {
                            *stock = hit.remaining.clone();
                            incoming_water = hit.incoming_water;
                            known_after_water = Some(hit.after_water);
                            hit.discharged.clone()
                        }
                        Err(hash) => {
                            let nat_water = Micrograms(natural.water_mass().0);
                            let (remaining, discharged, w, rem_water) = stock.mix_reach_fast(
                                &upstream,
                                natural,
                                deficit,
                                before_water,
                                nat_water,
                            )?;
                            let prev_stock = std::mem::replace(stock, remaining.clone());
                            incoming_water = w;
                            known_after_water = Some(rem_water);
                            reach_mixes.insert(
                                hash,
                                prev_stock,
                                upstream,
                                class,
                                deficit,
                                remaining,
                                discharged.clone(),
                                incoming_water,
                                rem_water,
                            );
                            discharged
                        }
                    }
                }
                WaterKind::Lake {
                    area_m2,
                    annual_rain_mm,
                    annual_evaporation_mm,
                    capacity_liters,
                } => {
                    let mut arrival = upstream;
                    arrival.add(natural)?;
                    incoming_water = arrival.water_mass();
                    stock.add(&arrival)?;
                    let rain = annual_water_slice(area_m2, annual_rain_mm, forcing.day)?;
                    rain_water = rain.water_mass();
                    self.ledger.natural_inputs.add(&rain)?;
                    stock.add(&rain)?;
                    let potential =
                        annual_water_slice(area_m2, annual_evaporation_mm, forcing.day)?
                            .water_mass()
                            .0;
                    let actual = potential.min(stock.water_mass().0);
                    stock.remove(&Chemical::water(), actual)?;
                    self.ledger.evaporated.add_one(Chemical::water(), actual)?;
                    evaporated_water = Micrograms(actual);
                    let discharge_water = stock
                        .water_mass()
                        .0
                        .saturating_sub(u128::from(capacity_liters) * 1_000_000_000);
                    stock.withdraw_water(discharge_water)?
                }
            };
            if let Some(downstream) = routing.downstream[slot] {
                incoming[downstream].add(&discharged)?;
            } else {
                self.ledger.water_exports.add(&discharged)?;
            }
            let withdrawn = if has_withdrawals
                && let Some(liters) = forcing.withdrawals_liters.get(&id).filter(|n| **n != 0)
            {
                known_after_water = None;
                let parcel = stock.withdraw_water(u128::from(*liters) * 1_000_000_000)?;
                self.ledger.water_exports.add(&parcel)?;
                parcel
            } else {
                Stock::default()
            };
            if present_error.is_none()
                && let Err(e) = present.add(stock)
            {
                present_error = Some(e);
            }
            if stock.has_unsupported() {
                flagged.push(id);
            }
            water.push(WaterDay {
                id,
                before_water,
                incoming_water,
                rain_water,
                evaporated_water,
                discharged,
                withdrawn,
                after_water: known_after_water.unwrap_or_else(|| stock.water_mass()),
            });
        }
        ensure(
            incoming.iter().all(|s| s.iter().next().is_none()),
            "unrouted daily water",
        )?;
        self.day = forcing.day;
        for stock in self.land_stocks.iter() {
            if !stock.items_slice().is_empty()
                && present_error.is_none()
                && let Err(e) = present.add(stock)
            {
                present_error = Some(e);
            }
        }
        // Same notes in the same order as `unsupported_processes`: water
        // nodes by id (only those whose final stock holds CaS or SO2), then
        // every land cell by id.
        flagged.sort_unstable();
        let mut unsupported = Vec::new();
        for id in flagged {
            let slot = self.slot_of(id).expect("flagged node");
            unsupported_notes("water", id, &self.stocks[slot], &mut unsupported);
        }
        for (m, stock) in self.routing.land_meta.iter().zip(self.land_stocks.iter()) {
            if stock.has_unsupported() {
                unsupported_notes("land", m.id, stock, &mut unsupported);
            }
        }
        debug_assert_eq!(unsupported, self.unsupported_processes());
        let report = DayReport {
            day: self.day,
            water,
            city_indicators: self.city_indicators()?,
            unsupported,
        };
        let present = match present_error {
            Some(e) => Err(e),
            None => present.finish(),
        };
        self.deposits = DepositCache(Arc::new(deposits_today));
        Ok((report, present))
    }
    pub fn unsupported_processes(&self) -> Vec<UnsupportedProcess> {
        let mut reports = Vec::new();
        for (kind, id, stock) in self
            .routing
            .by_id_slots
            .iter()
            .map(|&slot| ("water", self.routing.meta[slot].id, &self.stocks[slot]))
            .chain(
                self.routing
                    .land_meta
                    .iter()
                    .zip(self.land_stocks.iter())
                    .map(|(m, stock)| ("land", m.id, stock)),
            )
        {
            unsupported_notes(kind, id, stock, &mut reports);
        }
        reports
    }
}

struct MixEntry {
    hash: u64,
    stock: Stock,
    upstream: Stock,
    class: usize,
    deficit: u128,
    remaining: Stock,
    discharged: Stock,
    incoming_water: Micrograms,
    after_water: Micrograms,
}

struct MixCache {
    buckets: Vec<(u64, u32)>,
    entries: Vec<MixEntry>,
}

impl MixCache {
    fn with_capacity(nodes: usize) -> Self {
        let cap = (nodes.min(16_384).saturating_mul(2))
            .next_power_of_two()
            .max(64);
        Self {
            buckets: vec![(0, u32::MAX); cap],
            entries: Vec::with_capacity(cap / 2),
        }
    }
    #[inline]
    fn key_hash(stock: &Stock, upstream: &Stock, class: usize, deficit: u128) -> u64 {
        let mut h = stock.fingerprint();
        h = (h.rotate_left(13) ^ upstream.fingerprint()).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h = (h ^ (class as u64)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        if deficit != 0 {
            h = (h ^ (deficit as u64) ^ ((deficit >> 64) as u64))
                .wrapping_mul(0x94d0_49bb_1331_11eb);
        }
        (h ^ (h >> 30)) | 1
    }
    #[inline]
    fn bucket_index(hash: u64, mask: usize) -> usize {
        ((hash ^ (hash >> 32)) as usize) & mask
    }
    #[inline]
    fn get(
        &self,
        stock: &Stock,
        upstream: &Stock,
        class: usize,
        deficit: u128,
    ) -> std::result::Result<&MixEntry, u64> {
        let hash = Self::key_hash(stock, upstream, class, deficit);
        let mask = self.buckets.len() - 1;
        let mut b = Self::bucket_index(hash, mask);
        loop {
            let (bh, bi) = self.buckets[b];
            if bh == 0 {
                return Err(hash);
            }
            if bh == hash {
                let e = &self.entries[bi as usize];
                if e.class == class
                    && e.deficit == deficit
                    && e.stock == *stock
                    && e.upstream == *upstream
                {
                    return Ok(e);
                }
            }
            b = (b + 1) & mask;
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn insert(
        &mut self,
        hash: u64,
        stock: Stock,
        upstream: Stock,
        class: usize,
        deficit: u128,
        remaining: Stock,
        discharged: Stock,
        incoming_water: Micrograms,
        after_water: Micrograms,
    ) {
        if self.entries.len() * 2 >= self.buckets.len() {
            let new_len = self.buckets.len() * 2;
            let mask = new_len - 1;
            let mut buckets = vec![(0, u32::MAX); new_len];
            for (i, e) in self.entries.iter().enumerate() {
                let mut b = Self::bucket_index(e.hash, mask);
                while buckets[b].0 != 0 {
                    b = (b + 1) & mask;
                }
                buckets[b] = (e.hash, i as u32);
            }
            self.buckets = buckets;
        }
        let mask = self.buckets.len() - 1;
        let mut b = Self::bucket_index(hash, mask);
        while self.buckets[b].0 != 0 {
            b = (b + 1) & mask;
        }
        let id = self.entries.len() as u32;
        self.buckets[b] = (hash, id);
        self.entries.push(MixEntry {
            hash,
            stock,
            upstream,
            class,
            deficit,
            remaining,
            discharged,
            incoming_water,
            after_water,
        });
    }
}

fn unsupported_notes(kind: &str, id: u32, stock: &Stock, reports: &mut Vec<UnsupportedProcess>) {
    if !stock.has_unsupported() {
        return;
    }
    for c in stock.iter().map(|(c, _)| c) {
        if c.is("CaS") {
            reports.push(UnsupportedProcess {compartment:format!("{kind}:{id}"),description:"CaS hydrolysis / acid reaction and H2S generation are unmodelled; residue is retained, not inert or safe.".into()});
        }
        if c.is("SO2") {
            reports.push(UnsupportedProcess {compartment:format!("{kind}:{id}"),description:"SO2 dissolution equivalents retained; sulfite/bisulfite speciation, oxidation and acidity are unmodelled.".into()});
        }
    }
}

fn annual_slice(stock: &Stock, day: u64) -> Result<Stock> {
    let mut slice = Stock::default();
    // Calendar phase prevents large-day multiplication overflow.
    let phase = u128::from((day - 1) % 365);
    for (c, m) in stock.iter() {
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
    for (c, m) in stock.iter() {
        let value = map.entry(c.formula().to_owned()).or_insert(0_u128);
        *value = value.checked_add(m.0).ok_or(Error::Overflow)?;
    }
    Ok(map)
}

#[cfg(test)]
mod perf2_boundaries {
    use super::*;

    #[test]
    fn exceptional_natural_inputs_preserve_original_error_order_and_rollback() {
        for annual_overflows in [false, true] {
            let huge = Stock::new([(Chemical::water(), Micrograms(u128::MAX))]).unwrap();
            let nodes = [10, 20].map(|id| WaterNode {
                id,
                position: Point {
                    x_m: i64::from(id),
                    z_m: 0,
                },
                downstream: None,
                kind: WaterKind::Reach,
                stock: Stock::default(),
                annual_input: if id == 10 {
                    Stock::default()
                } else if annual_overflows {
                    huge.clone()
                } else {
                    Stock::water(1)
                },
            });
            let mut env = Environment::new(
                u64::from(annual_overflows),
                nodes.into(),
                vec![],
                vec![],
                vec![],
                AirModel::bundled().unwrap(),
            )
            .unwrap();
            if !annual_overflows {
                // A valid accumulated boundary ledger whose next input cannot
                // fit. The first node's bad withdrawal must still fail first.
                env.ledger.natural_inputs = huge.clone();
                env.ledger.water_exports = huge;
                env.validate().unwrap();
            }
            let before = env.clone();
            assert_eq!(
                env.advance_day(DayForcing {
                    day: env.day() + 1,
                    emissions: vec![],
                    rain_mm_day: 0.0,
                    withdrawals_liters: BTreeMap::from([(10, 1)]),
                }),
                Err(Error::Invalid("water withdrawal exceeds stock".into()))
            );
            assert_eq!(env, before);
        }
    }
}

#[cfg(test)]
mod w4 {
    use super::*;

    fn reach(id: u32, next: Option<u32>) -> WaterNode {
        WaterNode {
            id,
            position: Point {
                x_m: i64::from(id) * 1000,
                z_m: 0,
            },
            downstream: next,
            kind: WaterKind::Reach,
            stock: Stock::water(1000),
            annual_input: Stock::water(365_000),
        }
    }
    /// Two reaches into a lake, two land cells (one never touched by any
    /// release), surfaces on water and land downwind of the source.
    fn environment() -> Environment {
        let lake = WaterNode {
            id: 3,
            position: Point { x_m: 3000, z_m: 0 },
            downstream: None,
            kind: WaterKind::Lake {
                area_m2: 365_000,
                annual_rain_mm: 300,
                annual_evaporation_mm: 1000,
                capacity_liters: 10_000_000,
            },
            stock: Stock::water(5_000_000),
            annual_input: Stock::default(),
        };
        let cell = |id: u32, x_m: i64| LandCell {
            id,
            position: Point { x_m, z_m: 0 },
            stock: Stock::default(),
        };
        let surface = |x_m: i64, wet: bool, target: SurfaceTarget| Surface {
            position: Point { x_m, z_m: 0 },
            area_m2: 1_000_000,
            wet,
            target,
        };
        Environment::new(
            0,
            vec![reach(1, Some(2)), reach(2, Some(3)), lake],
            vec![cell(1, 1500), cell(2, 9000)],
            vec![
                surface(1000, true, SurfaceTarget::Water(1)),
                surface(1500, false, SurfaceTarget::Land(1)),
                surface(3000, true, SurfaceTarget::Water(3)),
            ],
            vec![Intake {
                city_id: 1,
                water_node: 2,
            }],
            AirModel::bundled().unwrap(),
        )
        .unwrap()
    }
    fn gas(formula: &str, ug: u128) -> Stock {
        Stock::new([(Chemical::new(formula, Phase::Gas).unwrap(), Micrograms(ug))]).unwrap()
    }
    fn forcing(env: &Environment, plume: Stock, rain: f64) -> DayForcing {
        let day = env.day() + 1;
        let release = |port: &str, release, stock| Emission {
            day,
            facility_id: 7,
            port: port.into(),
            position: Point { x_m: 0, z_m: 0 },
            release,
            stock,
        };
        let salt = Stock::new([
            (Chemical::water(), Micrograms(2_000_000_000)),
            (
                Chemical::new("CaCl2", Phase::Aqueous).unwrap(),
                Micrograms(3_000_000),
            ),
        ])
        .unwrap();
        let residue = Stock::new([(
            Chemical::new("CaS", Phase::Solid).unwrap(),
            Micrograms(5_000),
        )])
        .unwrap();
        DayForcing {
            day,
            emissions: vec![
                release("air", Release::Air, plume),
                release("effluent", Release::Water(1), salt),
                release("residue", Release::Land(1), residue),
            ],
            rain_mm_day: rain,
            withdrawals_liters: BTreeMap::new(),
        }
    }

    /// The daily audit sums the same final inventories as the full audit:
    /// a state broken in any compartment fails the day exactly when the full
    /// audit of that state is unbalanced, and the day leaves it unchanged.
    #[test]
    fn daily_audit_finds_every_corruption_the_full_audit_finds() {
        let mut env = environment();
        for _ in 0..3 {
            let f = forcing(&env, gas("HCl", 1_000_000_000), 1.0);
            env.advance_day(f).unwrap();
            assert_eq!(
                env.conservation_audit().unwrap(),
                env.full_conservation_audit().unwrap()
            );
        }
        let extra = Stock::new([(
            Chemical::new("NaCl", Phase::Aqueous).unwrap(),
            Micrograms(1),
        )])
        .unwrap();
        type Corrupt = fn(&mut Environment, &Stock);
        let corruptions: [(&str, Corrupt); 6] = [
            ("reach", |e, s| {
                let slot = e.slot_of(1).unwrap();
                Arc::make_mut(&mut e.stocks)[slot].add(s).unwrap()
            }),
            ("lake", |e, s| {
                let slot = e.slot_of(3).unwrap();
                Arc::make_mut(&mut e.stocks)[slot].add(s).unwrap()
            }),
            // Land cell 2 receives nothing today: only the audit visits it.
            ("untouched land", |e, s| {
                let slot = e.land_slot_of(2).unwrap();
                Arc::make_mut(&mut e.land_stocks)[slot].add(s).unwrap();
                e.land_cache = LazyMapCache::default();
            }),
            ("ledger", |e, s| e.ledger.natural_inputs.add(s).unwrap()),
            ("exports", |e, s| e.ledger.water_exports.add(s).unwrap()),
            ("initial", |e, s| e.initial.add(s).unwrap()),
        ];
        for (name, corrupt) in corruptions {
            let mut broken = env.clone();
            corrupt(&mut broken, &extra);
            broken.audit = AuditCache::default();
            assert!(
                !broken.full_conservation_audit().unwrap().balanced,
                "{name}"
            );
            assert!(!broken.conservation_audit().unwrap().balanced, "{name}");
            let before = broken.clone();
            let f = forcing(&broken, gas("HCl", 1_000_000_000), 1.0);
            assert_eq!(
                broken.advance_day(f),
                Err(Error::Invalid("daily conservation".into())),
                "{name}"
            );
            assert_eq!(broken, before, "{name}: a failed day changes nothing");
            assert!(
                broken.validate().is_err(),
                "{name}: loading would refuse it"
            );
        }
        // The cached audit belongs to one state: extraction clears it.
        let before = env.conservation_audit().unwrap();
        let parcel = env.extract_water(2, 1).unwrap();
        assert!(parcel.water_mass().0 > 0);
        let after = env.conservation_audit().unwrap();
        assert_ne!(after.exported, before.exported);
        assert_eq!(after, env.full_conservation_audit().unwrap());
        assert!(after.balanced);
    }

    /// Reusing yesterday's deposition gives the same day as recomputing it,
    /// and the reuse happens only for an exactly equal plume.
    #[test]
    fn reused_deposition_equals_recomputed_deposition() {
        let mut cached = environment();
        let mut fresh = environment();
        let plumes = [
            (gas("HCl", 1_000_000_000), 1.0),
            (gas("HCl", 1_000_000_000), 1.0),
            (gas("HCl", 1_000_000_001), 1.0),
            (gas("HCl", 1_000_000_001), 0.5),
            (gas("SO2", 2_000_000_000), 0.5),
            (gas("SO2", 2_000_000_000), 0.5),
        ];
        for (plume, rain) in plumes {
            let report = cached
                .advance_day(forcing(&cached, plume.clone(), rain))
                .unwrap();
            fresh.deposits = DepositCache::default();
            assert_eq!(
                report,
                fresh.advance_day(forcing(&fresh, plume, rain)).unwrap()
            );
            assert_eq!(cached, fresh);
            assert_eq!(cached.save_json().unwrap(), fresh.save_json().unwrap());
            assert_eq!(cached.deposits.0.len(), 1);
        }
        // An exactly equal plume takes the remembered result (poisoned here to
        // make the reuse visible); any difference recomputes it.
        let mut poisoned = cached.clone();
        let memo = &poisoned.deposits.0[0];
        let wrong = DepositMemo {
            source: memo.source,
            emitted: memo.emitted.clone(),
            rain_bits: memo.rain_bits,
            deposits: vec![],
            exported: memo.emitted.clone(),
        };
        poisoned.deposits = DepositCache(Arc::new(vec![wrong]));
        let mut other = poisoned.clone();
        poisoned
            .advance_day(forcing(&poisoned, gas("SO2", 2_000_000_000), 0.5))
            .unwrap();
        assert_eq!(poisoned.last_plumes()[0].emitted, gas("SO2", 2_000_000_000));
        let so2 = Chemical::new("SO2", Phase::Gas).unwrap();
        assert_eq!(
            poisoned.ledger().air_exports.mass(&so2).0,
            cached.ledger().air_exports.mass(&so2).0 + 2_000_000_000
        );
        other
            .advance_day(forcing(&other, gas("SO2", 2_000_000_000), 0.25))
            .unwrap();
        cached
            .advance_day(forcing(&cached, gas("SO2", 2_000_000_000), 0.25))
            .unwrap();
        assert_eq!(other, cached);
    }

    #[test]
    fn precomputed_lake_is_the_first_lake_by_id() {
        let env = environment();
        assert_eq!(env.lake_node(), Some(3));
        assert_eq!(env.routing.lakes, vec![3]);
    }
}
