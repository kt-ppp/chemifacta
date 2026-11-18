//! Daily conservative transport, independent of display and economics.
//! Model assumptions, references and coupling contract: docs/environment/M13.md.
#![forbid(unsafe_code)]

mod air;
mod indicators;
mod material;
mod process;
mod save;
mod shared;
mod world;

pub use air::*;
pub use indicators::*;
pub use material::*;
pub use world::WorldGrid;

use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, hash_map::Entry},
    sync::Arc,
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

/// Derived topology and interned annual inputs, rebuilt on validated loading.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Routing {
    slots: BTreeMap<u32, usize>,
    downstream: Vec<Option<usize>>,
    node_indices: Vec<usize>,
    annual_classes: Vec<Stock>,
    annual_class: Vec<usize>,
    annual_counts: Vec<usize>,
    /// Holdup water (µg) of each reach slot (BAL3): one day of the natural
    /// water of its catchment, summed through upstream reaches (0 for lakes).
    /// This is exactly the initial holdup `from_region` gives every reach.
    holdups: Vec<u128>,
    /// Lake node ids in id order (node kinds never change after construction).
    lakes: Vec<u32>,
}

/// Owns all environmental inventories. No camera, LOD, region visibility or
/// economic events are inputs. Save/restore through save_json/load_json only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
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
    world_grid: Option<WorldGrid>,
    #[serde(skip)]
    order: Arc<Vec<u32>>,
    #[serde(skip)]
    routing: Arc<Routing>,
    #[serde(skip)]
    audit: AuditCache,
    #[serde(skip)]
    deposits: DepositCache,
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
        let mut state = Self {
            day,
            nodes: Arc::new(node_map),
            land: Arc::new(land_map),
            surfaces: Arc::new(surfaces),
            intakes: Arc::new(intakes),
            air,
            initial: Stock::default(),
            ledger: BoundaryLedger::default(),
            last_plumes: Vec::new(),
            world_grid: None,
            order: Arc::default(),
            routing: Arc::default(),
            audit: AuditCache::default(),
            deposits: DepositCache::default(),
        };
        Arc::make_mut(&mut state.intakes).sort_by_key(|i| i.city_id);
        Arc::make_mut(&mut state.surfaces)
            .sort_by_key(|s| (s.target, s.position.x_m, s.position.z_m));
        state.initial = state.present()?;
        state.rebuild()?;
        state.validate()?;
        Ok(state)
    }
    /// Holdup water (µg) a reach keeps (BAL3): one day of the natural water of
    /// its catchment. A reach below it (after withdrawals) restores it from
    /// its arriving water before the rest flows on. None for a lake or an
    /// unknown node.
    pub fn reach_holdup(&self, node: u32) -> Option<Micrograms> {
        let slot = *self.routing.slots.get(&node)?;
        matches!(self.nodes[&node].kind, WaterKind::Reach)
            .then(|| Micrograms(self.routing.holdups[slot]))
    }

    /// Minimum daily water flow (µg/day) in a reach across the seasonal cycle
    /// (BAL7b B1). Catchment runoff is currently uniform over the year (`BAL3`),
    /// so this equals `reach_holdup`; when seasonal curves are introduced later,
    /// dry-season minimum flow will be exposed here for intake checks.
    pub fn reach_min_daily_flow(&self, node: u32) -> Option<Micrograms> {
        self.reach_holdup(node)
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
        let target = *self
            .routing
            .slots
            .get(&node)
            .ok_or_else(|| Error::Invalid("missing arrival node".into()))?;
        let mut incoming = vec![0u128; self.order.len()];
        // Slots downstream of a lake, whose arrival this preview cannot give.
        let mut unknown = vec![false; self.order.len()];
        for e in emissions {
            if let Release::Water(id) = e.release {
                let slot = *self
                    .routing
                    .slots
                    .get(&id)
                    .ok_or_else(|| Error::Invalid("missing water release".into()))?;
                incoming[slot] = incoming[slot]
                    .checked_add(e.stock.water_mass().0)
                    .ok_or(Error::Overflow)?;
            }
        }
        let phase = u128::from((day.max(1) - 1) % 365);
        for (slot, id) in self.order.iter().enumerate() {
            if slot == target {
                ensure(!unknown[slot], "arrival below a lake")?;
                return Ok(Micrograms(incoming[slot]));
            }
            let Some(next) = self.routing.downstream[slot] else {
                continue;
            };
            let node = &self.nodes[id];
            if !matches!(node.kind, WaterKind::Reach) {
                unknown[next] = true;
                continue;
            }
            unknown[next] |= unknown[slot];
            let annual = node.annual_input.water_mass().0;
            let natural = annual.checked_mul(phase + 1).ok_or(Error::Overflow)? / 365
                - annual.checked_mul(phase).ok_or(Error::Overflow)? / 365;
            let arrival = incoming[slot].checked_add(natural).ok_or(Error::Overflow)?;
            let deficit = self.routing.holdups[slot].saturating_sub(node.stock.water_mass().0);
            incoming[next] = incoming[next]
                .checked_add(arrival - deficit.min(arrival))
                .ok_or(Error::Overflow)?;
        }
        Err(Error::Invalid("missing arrival node".into()))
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
        self.audit = AuditCache::default();
        Arc::make_mut(&mut self.nodes)
            .get_mut(&node)
            .expect("checked extraction node")
            .stock = stock;
        self.ledger.water_exports = exported;
        Ok(parcel)
    }
    /// SALT1b-2: immediate conservative extraction of exactly `parcel` (each
    /// chemical at most what the node holds) before production: a lake's
    /// drawable liquor when its crust stays (docs/process/SALT1b.md). Like
    /// `extract_water`, a transfer to a caller-owned parcel recorded as water
    /// export in this subsystem.
    pub fn extract_parcel(&mut self, node: u32, parcel: &Stock) -> Result<Stock> {
        let mut stock = self
            .nodes
            .get(&node)
            .ok_or_else(|| Error::Invalid("missing extraction node".into()))?
            .stock
            .clone();
        for (c, m) in parcel.entries() {
            if m.0 > stock.mass(c).0 {
                return Err(Error::Invalid("parcel withdrawal exceeds stock".into()));
            }
            stock.remove(c, m.0)?;
        }
        let mut exported = self.ledger.water_exports.clone();
        exported.add(parcel)?;
        self.audit = AuditCache::default();
        Arc::make_mut(&mut self.nodes)
            .get_mut(&node)
            .expect("checked extraction node")
            .stock = stock;
        self.ledger.water_exports = exported;
        Ok(parcel.clone())
    }
    pub fn lake_node(&self) -> Option<u32> {
        if self.order.len() == self.nodes.len() && !self.nodes.is_empty() {
            return self.routing.lakes.first().copied();
        }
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
        for (id, node) in self.nodes.iter() {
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
        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(id) = ready.pop_first() {
            order.push(id);
            if let Some(next) = self.nodes[&id].downstream {
                let n = degrees.get_mut(&next).expect("checked id");
                *n -= 1;
                if *n == 0 {
                    ready.insert(next);
                }
            }
        }
        self.order = Arc::new(order);
        ensure(
            self.order.len() == self.nodes.len(),
            "cyclic drainage network",
        )?;
        let mut routing = Routing {
            lakes: self
                .nodes
                .values()
                .filter(|n| matches!(n.kind, WaterKind::Lake { .. }))
                .map(|n| n.id)
                .collect(),
            slots: self
                .order
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, i))
                .collect(),
            ..Routing::default()
        };
        // Only immutable entries participate in Ord; OnceLock view/hash caches
        // are excluded from Eq/Ord/Hash and cannot change a dictionary key.
        #[allow(clippy::mutable_key_type)]
        let mut classes = BTreeMap::new();
        let node_indices: BTreeMap<_, _> = self
            .nodes
            .keys()
            .enumerate()
            .map(|(i, id)| (*id, i))
            .collect();
        for id in self.order.iter() {
            let node = &self.nodes[id];
            routing.node_indices.push(node_indices[id]);
            routing
                .downstream
                .push(node.downstream.map(|id| routing.slots[&id]));
            let next = classes.len();
            let class = *classes.entry(node.annual_input.clone()).or_insert(next);
            if class == routing.annual_classes.len() {
                routing.annual_classes.push(node.annual_input.clone());
                routing.annual_counts.push(0);
            }
            routing.annual_class.push(class);
            routing.annual_counts[class] += 1;
        }
        // Reach holdups: natural annual water accumulated downstream through
        // reaches only (a lake starts its own account), one day of it. Order
        // is topological, so every upstream slot is final before its
        // downstream one. Saturating: a sum beyond u128 only arises from
        // inputs whose daily update is rejected as an overflow anyway.
        let mut natural = vec![0u128; self.order.len()];
        routing.holdups = vec![0; self.order.len()];
        for (slot, id) in self.order.iter().enumerate() {
            let node = &self.nodes[id];
            if !matches!(node.kind, WaterKind::Reach) {
                continue;
            }
            natural[slot] = natural[slot].saturating_add(node.annual_input.water_mass().0);
            routing.holdups[slot] = natural[slot] / 365;
            if let Some(next) = routing.downstream[slot]
                && matches!(self.nodes[&self.order[next]].kind, WaterKind::Reach)
            {
                natural[next] = natural[next].saturating_add(natural[slot]);
            }
        }
        self.routing = Arc::new(routing);
        Ok(())
    }
    fn present(&self) -> Result<Stock> {
        Stock::sum(
            self.nodes
                .values()
                .map(|node| &node.stock)
                .chain(self.land.values().map(|cell| &cell.stock)),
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
        for (id, cell) in self.land.iter() {
            ensure(*id == cell.id, "land id mismatch")?;
            cell.stock.validate()?;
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
            self.full_conservation_audit()?.balanced,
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
                    e.stock
                        .iter()
                        .map(|(c, _)| c)
                        .all(|c| c.phase() == Phase::Gas),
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
        let (report, present) = next.advance_inner(forcing)?;
        // The present inventory was summed over the same final stocks while
        // they were updated; tests (debug builds) also recompute it from
        // every compartment.
        let audit = next.audit_of(present?)?;
        debug_assert_eq!(audit, next.full_conservation_audit()?);
        ensure(audit.balanced, "daily conservation")?;
        next.audit = AuditCache(Some(Arc::new(audit)));
        *self = next;
        Ok(report)
    }
    /// The daily update and, separately, the exact sum of all final water and
    /// land inventories (its error, if any, ranks after every update error,
    /// as the audit that follows the update in the original order).
    fn advance_inner(&mut self, forcing: DayForcing) -> Result<(DayReport, Result<Stock>)> {
        self.audit = AuditCache::default();
        let previous_deposits = std::mem::take(&mut self.deposits).0;
        let mut deposits_today: Vec<DepositMemo> = Vec::new();
        let mut incoming = vec![Stock::default(); self.order.len()];
        self.last_plumes.clear();
        for e in forcing.emissions {
            self.ledger.emissions.add(&e.stock)?;
            match e.release {
                Release::Water(id) => incoming[self.routing.slots[&id]].add(&e.stock)?,
                Release::Land(id) => Arc::make_mut(&mut self.land)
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
                                incoming[self.routing.slots[&id]].add(&stock)?
                            }
                            SurfaceTarget::Land(id) => Arc::make_mut(&mut self.land)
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
            for node in self.routing.lakes.iter().map(|id| &self.nodes[id]) {
                if let WaterKind::Lake {
                    area_m2,
                    annual_rain_mm,
                    ..
                } = node.kind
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
        let mut water = Vec::with_capacity(self.nodes.len());
        // Memoize exact local inputs, never a "steady" classification. Every
        // reach still receives its actual routed daily parcel and is audited.
        #[allow(clippy::mutable_key_type)] // Stock caches never change equality/hash.
        let mut reach_mixes = HashMap::with_hasher(FastBuild::default());
        let mut present = StockSum::default();
        let mut present_error = None;
        let mut flagged = Vec::new();
        let nodes = Arc::make_mut(&mut self.nodes);
        // Take disjoint mutable references by their precomputed sorted index.
        // Each node occurs once in the validated topological order.
        let mut ordered_nodes: Vec<_> = nodes.values_mut().map(Some).collect();
        for (slot, id) in self.order.iter().enumerate() {
            let node = ordered_nodes[self.routing.node_indices[slot]]
                .take()
                .expect("ordered id");
            let before_water = node.stock.water_mass();
            let class = self.routing.annual_class[slot];
            // On exceptional quantities replay additions at their original
            // nodes, preserving which error wins if a withdrawal also fails.
            let natural = annual[class].as_ref().map_err(Clone::clone)?;
            if !aggregated {
                self.ledger.natural_inputs.add(natural)?;
            }
            let upstream = std::mem::take(&mut incoming[slot]);
            let incoming_water;
            let mut rain_water = Micrograms(0);
            let mut evaporated_water = Micrograms(0);
            let discharged = match node.kind {
                WaterKind::Reach => {
                    // BAL3: water withdrawn from the holdup is restored from
                    // today's arrival before the rest flows on.
                    let deficit = self.routing.holdups[slot].saturating_sub(before_water.0);
                    // Compare the exact pre-mix parcels before allocating an
                    // arrival. The class identifies an immutable annual input,
                    // and therefore the exact natural parcel on this day.
                    match reach_mixes.entry((node.stock.clone(), upstream, class, deficit)) {
                        Entry::Occupied(entry) => {
                            let (remaining, discharged, water): &(Stock, Stock, Micrograms) =
                                entry.get();
                            node.stock = remaining.clone();
                            incoming_water = *water;
                            discharged.clone()
                        }
                        Entry::Vacant(entry) => {
                            let (remaining, discharged, water) =
                                node.stock.mix_reach(&entry.key().1, natural, deficit)?;
                            node.stock = remaining;
                            incoming_water = water;
                            entry.insert((node.stock.clone(), discharged.clone(), incoming_water));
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
                    node.stock.add(&arrival)?;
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
                    let discharge_water = node
                        .stock
                        .water_mass()
                        .0
                        .saturating_sub(u128::from(capacity_liters) * 1_000_000_000);
                    node.stock.withdraw_water(discharge_water)?
                }
            };
            if let Some(downstream) = self.routing.downstream[slot] {
                incoming[downstream].add(&discharged)?;
            } else {
                self.ledger.water_exports.add(&discharged)?;
            }
            let withdrawn =
                if let Some(liters) = forcing.withdrawals_liters.get(id).filter(|n| **n != 0) {
                    let parcel = node
                        .stock
                        .withdraw_water(u128::from(*liters) * 1_000_000_000)?;
                    self.ledger.water_exports.add(&parcel)?;
                    parcel
                } else {
                    Stock::default()
                };
            if present_error.is_none()
                && let Err(e) = present.add(&node.stock)
            {
                present_error = Some(e);
            }
            if node.stock.has_unsupported() {
                flagged.push(*id);
            }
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
        ensure(
            incoming.iter().all(|s| s.iter().next().is_none()),
            "unrouted daily water",
        )?;
        self.day = forcing.day;
        for cell in self.land.values() {
            if present_error.is_none()
                && let Err(e) = present.add(&cell.stock)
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
            unsupported_notes("water", id, &self.nodes[&id].stock, &mut unsupported);
        }
        for cell in self.land.values() {
            unsupported_notes("land", cell.id, &cell.stock, &mut unsupported);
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
            .nodes
            .values()
            .map(|n| ("water", n.id, &n.stock))
            .chain(self.land.values().map(|n| ("land", n.id, &n.stock)))
        {
            unsupported_notes(kind, id, stock, &mut reports);
        }
        reports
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
                Arc::make_mut(&mut e.nodes)
                    .get_mut(&1)
                    .unwrap()
                    .stock
                    .add(s)
                    .unwrap()
            }),
            ("lake", |e, s| {
                Arc::make_mut(&mut e.nodes)
                    .get_mut(&3)
                    .unwrap()
                    .stock
                    .add(s)
                    .unwrap()
            }),
            // Land cell 2 receives nothing today: only the audit visits it.
            ("untouched land", |e, s| {
                Arc::make_mut(&mut e.land)
                    .get_mut(&2)
                    .unwrap()
                    .stock
                    .add(s)
                    .unwrap()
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
