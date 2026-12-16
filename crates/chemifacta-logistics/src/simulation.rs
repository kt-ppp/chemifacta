use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Catalog, FreightRequest, Grams, LinkId, LogisticsError, Network, NodeId, RouteQuote, add, ceil,
    require,
};

const SAVE_VERSION: u32 = 1;
const MAX_SAVE_BYTES: usize = 64 * 1024 * 1024;
pub const SECONDS_PER_DAY: u64 = 86_400;
pub type Inventory = BTreeMap<String, Grams>;
type Reservations = BTreeMap<u64, BTreeMap<LinkId, Grams>>;

fn credit(inventory: &mut Inventory, cargo: &str, amount: Grams) -> Result<(), LogisticsError> {
    if amount.0 == 0 {
        return Ok(());
    }
    let before = inventory.get(cargo).copied().unwrap_or_default();
    inventory.insert(cargo.into(), Grams(add(before.0, amount.0)?));
    Ok(())
}
fn debit(inventory: &mut Inventory, cargo: &str, amount: Grams) -> Result<(), LogisticsError> {
    let before = inventory.get(cargo).copied().unwrap_or_default();
    let after = before
        .0
        .checked_sub(amount.0)
        .ok_or(LogisticsError::Insufficient)?;
    if after == 0 {
        inventory.remove(cargo);
    } else {
        inventory.insert(cargo.into(), Grams(after));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shipment {
    pub id: u64,
    pub quote: RouteQuote,
    pub departure_day: u64,
    pub arrival_day: u64,
    pub leg_entry_days: Vec<u64>,
}
impl Shipment {
    fn schedule(id: u64, quote: RouteQuote, departure_day: u64) -> Result<Self, LogisticsError> {
        let mut elapsed = 0;
        let mut leg_entry_days = Vec::new();
        for leg in &quote.legs {
            leg_entry_days.push(add(departure_day, elapsed / SECONDS_PER_DAY)?);
            elapsed = add(elapsed, leg.duration_seconds)?;
        }
        let arrival_day = add(
            departure_day,
            ceil(u128::from(elapsed), u128::from(SECONDS_PER_DAY))?.max(1),
        )?;
        Ok(Self {
            id,
            quote,
            departure_day,
            arrival_day,
            leg_entry_days,
        })
    }
}

/// Freight entering one link on one day (T1 display read).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkFlow {
    /// Cargo mass (g) of the lots entering the link.
    pub cargo_grams: u64,
    /// Their nominal load (g): cargo / container load factor, as capacity
    /// counts it.
    pub load_grams: u64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportLedger {
    /// Material crossing this logistics state's boundary, not extra stock.
    pub imported: Inventory,
    pub exported: Inventory,
    pub charged_microcredits: u64,
    pub required_energy_joules: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoBalance {
    pub imported: Grams,
    pub at_nodes: Grams,
    pub in_transit: Grams,
    pub recovered_residue: Grams,
    pub exported: Grams,
}
impl CargoBalance {
    pub fn is_balanced(&self) -> bool {
        u128::from(self.imported.0)
            == u128::from(self.at_nodes.0)
                + u128::from(self.in_transit.0)
                + u128::from(self.recovered_residue.0)
                + u128::from(self.exported.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogisticsState {
    catalog: Catalog,
    network: Network,
    day: u64,
    next_shipment_id: u64,
    stock: BTreeMap<NodeId, Inventory>,
    residue: BTreeMap<NodeId, Inventory>,
    in_flight: BTreeMap<u64, Shipment>,
    reservations: Reservations,
    ledger: TransportLedger,
    /// T1: the coefficients of a save from before a catalogue change, kept
    /// only while lots dispatched under them are on their way (their route,
    /// schedule and cost were fixed at dispatch). Omitted when None, so
    /// saves keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prior: Option<PriorCatalog>,
}

/// The catalogue the lots with an ID below `before_shipment` were quoted
/// with (T1 migration).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriorCatalog {
    pub catalog: Catalog,
    pub before_shipment: u64,
}

#[derive(Serialize, Deserialize)]
struct Save {
    version: u32,
    state: LogisticsState,
}

/// PERF4: only the day and the number of lots on their way, read from a save
/// without building (and checking) the whole state.
#[derive(Deserialize)]
struct SavedSummary {
    version: u32,
    state: SavedSummaryState,
}

#[derive(Deserialize)]
struct SavedSummaryState {
    day: u64,
    in_flight: BTreeMap<u64, serde::de::IgnoredAny>,
}

impl LogisticsState {
    /// The day and the count of lots on their way of a save `save_json`
    /// wrote (what `load_json(bytes)` then `day()` and `shipments().len()`
    /// give), without the cost of loading it. The save is not validated:
    /// pass bytes this build wrote or already loaded.
    pub fn saved_summary(bytes: &[u8]) -> Result<(u64, usize), LogisticsError> {
        require(bytes.len() <= MAX_SAVE_BYTES, "save exceeds 64 MiB")?;
        let saved: SavedSummary =
            serde_json::from_slice(bytes).map_err(|e| LogisticsError::Invalid(e.to_string()))?;
        if saved.version != SAVE_VERSION {
            return Err(LogisticsError::SaveVersion);
        }
        Ok((saved.state.day, saved.state.in_flight.len()))
    }

    pub fn new(mut catalog: Catalog, mut network: Network) -> Result<Self, LogisticsError> {
        catalog.canonicalize()?;
        network.rebuild(&catalog)?;
        Ok(Self {
            catalog,
            network,
            day: 0,
            next_shipment_id: 1,
            stock: BTreeMap::new(),
            residue: BTreeMap::new(),
            in_flight: BTreeMap::new(),
            reservations: BTreeMap::new(),
            ledger: TransportLedger::default(),
            prior: None,
        })
    }
    /// T1 (coordinator decision 2026-11-10): move a state saved with older
    /// transport coefficients to `catalog`. Every link is derived again with
    /// the new coefficients (capacity, construction) and later dispatches pay
    /// the new rates; lots already on their way keep the route, schedule and
    /// cost fixed at dispatch (validated with the old catalogue until they
    /// arrive). Returns whether anything changed. Atomic: refused, with the
    /// state unchanged, when a saved cargo is missing from `catalog`, a link
    /// leaves the new modes' grade limits, a booked day no longer fits the
    /// new capacities, or an earlier migration still has lots on their way.
    pub fn migrate_catalog(&mut self, mut catalog: Catalog) -> Result<bool, LogisticsError> {
        catalog.canonicalize()?;
        if catalog == self.catalog {
            return Ok(false);
        }
        require(self.prior.is_none(), "an earlier migration is pending")?;
        let mut next = self.clone();
        for link in next.network.links.values_mut() {
            link.derive(&catalog)?;
        }
        next.prior = (!self.in_flight.is_empty()).then(|| PriorCatalog {
            catalog: self.catalog.clone(),
            before_shipment: self.next_shipment_id,
        });
        next.catalog = catalog;
        next.validate()?;
        *self = next;
        Ok(true)
    }
    /// The coefficients of a save migrated with lots still on their way.
    pub fn prior_catalog(&self) -> Option<&PriorCatalog> {
        self.prior.as_ref()
    }
    /// The catalogue a lot on its way was quoted with.
    fn quoted_with(&self, shipment: u64) -> &Catalog {
        match &self.prior {
            Some(p) if shipment < p.before_shipment => &p.catalog,
            _ => &self.catalog,
        }
    }
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
    pub fn network(&self) -> &Network {
        &self.network
    }
    /// T1b: a network checked by the caller (`refresh_links`).
    pub(crate) fn replace_network(&mut self, network: Network) {
        self.network = network;
    }
    pub fn day(&self) -> u64 {
        self.day
    }
    pub fn stock(&self) -> &BTreeMap<NodeId, Inventory> {
        &self.stock
    }
    pub fn recovered_residue(&self) -> &BTreeMap<NodeId, Inventory> {
        &self.residue
    }
    pub fn shipments(&self) -> &BTreeMap<u64, Shipment> {
        &self.in_flight
    }
    pub fn reservations(&self) -> &BTreeMap<u64, BTreeMap<LinkId, Grams>> {
        &self.reservations
    }
    pub fn ledger(&self) -> &TransportLedger {
        &self.ledger
    }
    pub fn amount(&self, node: NodeId, cargo: &str) -> Grams {
        self.stock
            .get(&node)
            .and_then(|i| i.get(cargo))
            .copied()
            .unwrap_or_default()
    }
    /// Import once after M10/process has transferred ownership of the parcel.
    /// This API never withdraws from M10 itself.
    pub fn deposit(
        &mut self,
        node: NodeId,
        cargo: &str,
        amount: Grams,
    ) -> Result<(), LogisticsError> {
        require(self.network.nodes().contains_key(&node), "inventory node")?;
        self.catalog.cargo(cargo)?;
        let mut stock = self.stock.get(&node).cloned().unwrap_or_default();
        let mut imported = self.ledger.imported.clone();
        credit(&mut stock, cargo, amount)?;
        credit(&mut imported, cargo, amount)?;
        if !stock.is_empty() {
            self.stock.insert(node, stock);
        }
        self.ledger.imported = imported;
        Ok(())
    }
    /// Transfer to a process/caller, counted as a boundary export.
    pub fn withdraw(
        &mut self,
        node: NodeId,
        cargo: &str,
        amount: Grams,
    ) -> Result<Grams, LogisticsError> {
        require(self.network.nodes().contains_key(&node), "inventory node")?;
        self.catalog.cargo(cargo)?;
        let mut stock = self.stock.get(&node).cloned().unwrap_or_default();
        let mut exported = self.ledger.exported.clone();
        debit(&mut stock, cargo, amount)?;
        credit(&mut exported, cargo, amount)?;
        if stock.is_empty() {
            self.stock.remove(&node);
        } else {
            self.stock.insert(node, stock);
        }
        self.ledger.exported = exported;
        Ok(amount)
    }
    /// Reserves nominal throughput on each leg's entry day. If any future
    /// reservation fails, no stock, reservations or accounting are changed.
    /// The lot takes the cheapest route (by `request.metric`). T1: when that
    /// route is full on a day the lot would enter one of its links, the lot
    /// takes the cheapest route that still has room on every link for every
    /// day already booked; when there is none it waits (`Capacity`). No
    /// splitting; the caller may retry on a later day.
    pub fn dispatch(&mut self, request: &FreightRequest) -> Result<u64, LogisticsError> {
        self.dispatch_avoiding(request, &BTreeSet::new())
    }
    /// `dispatch` without the `closed` links (T1b: land links under the
    /// water of the day; see `Network::submerged_links`). `NoRoute` when no
    /// open route joins the ends.
    pub fn dispatch_avoiding(
        &mut self,
        request: &FreightRequest,
        closed: &BTreeSet<LinkId>,
    ) -> Result<u64, LogisticsError> {
        require(
            request.from != request.to,
            "dispatch requires different endpoints",
        )?;
        if self.amount(request.from, &request.cargo).0 < request.amount.0 {
            return Err(LogisticsError::Insufficient);
        }
        let quote =
            self.network
                .route_avoiding(&self.catalog, request, &BTreeMap::new(), closed)?;
        let mut shipment = Shipment::schedule(self.next_shipment_id, quote, self.day)?;
        let mut reservations = self.reservations.clone();
        if let Err(e) = reserve(&self.network, &shipment, &mut reservations, self.day) {
            if e != LogisticsError::Capacity {
                return Err(e);
            }
            // The busiest booked day of every link: a detour fitting under it
            // fits whichever day the lot enters the link.
            let mut usage = BTreeMap::<LinkId, Grams>::new();
            for links in self.reservations.values() {
                for (&link, &load) in links {
                    let used = usage.entry(link).or_default();
                    used.0 = used.0.max(load.0);
                }
            }
            let quote = match self
                .network
                .route_avoiding(&self.catalog, request, &usage, closed)
            {
                Ok(q) => q,
                Err(LogisticsError::NoRoute) => return Err(LogisticsError::Capacity),
                Err(e) => return Err(e),
            };
            shipment = Shipment::schedule(self.next_shipment_id, quote, self.day)?;
            reservations = self.reservations.clone();
            reserve(&self.network, &shipment, &mut reservations, self.day)?;
        }
        let next = add(self.next_shipment_id, 1)?;
        let cost = add(
            self.ledger.charged_microcredits,
            shipment.quote.cost_microcredits,
        )?;
        let energy = add(
            self.ledger.required_energy_joules,
            shipment.quote.energy_joules,
        )?;
        let mut stock = self.stock.get(&request.from).cloned().unwrap_or_default();
        debit(&mut stock, &request.cargo, request.amount)?;
        self.stock.insert(request.from, stock);
        self.reservations = reservations;
        self.ledger.charged_microcredits = cost;
        self.ledger.required_energy_joules = energy;
        let id = shipment.id;
        self.in_flight.insert(id, shipment);
        self.next_shipment_id = next;
        Ok(id)
    }
    /// T1 display read: the freight entering each link on `day` (a day not
    /// before today), from the lots on their way: cargo mass and nominal load
    /// (cargo / container load factor) per link. Read only.
    pub fn link_flows(&self, day: u64) -> Result<BTreeMap<LinkId, LinkFlow>, LogisticsError> {
        let mut flows = BTreeMap::<LinkId, LinkFlow>::new();
        for shipment in self.in_flight.values() {
            for (leg, &entry) in shipment.quote.legs.iter().zip(&shipment.leg_entry_days) {
                if entry != day {
                    continue;
                }
                let flow = flows.entry(leg.link).or_default();
                flow.cargo_grams = add(flow.cargo_grams, shipment.quote.request.amount.0)?;
                flow.load_grams = add(flow.load_grams, leg.load_grams)?;
            }
        }
        Ok(flows)
    }
    /// T1: add a line the player built (its new nodes, then its links in
    /// order, each dedicated to `cargo` when given). Atomic.
    pub fn add_line(
        &mut self,
        world: &chemifacta_world::RegionTruth,
        nodes: &[crate::Node],
        links: &[crate::LinkPlan],
        cargo: Option<&str>,
    ) -> Result<(), LogisticsError> {
        self.add_line_sized(world, nodes, links, cargo, None)
    }

    /// BAL7b B2: `add_line` with an explicit pipeline diameter (mm); `None`
    /// keeps the catalog's default mode specification.
    pub fn add_line_sized(
        &mut self,
        world: &chemifacta_world::RegionTruth,
        nodes: &[crate::Node],
        links: &[crate::LinkPlan],
        cargo: Option<&str>,
        pipe_diameter_mm: Option<u32>,
    ) -> Result<(), LogisticsError> {
        let mut network = self.network.clone();
        for node in nodes {
            network.add_node(node.clone())?;
        }
        for plan in links {
            network.add_dedicated_link_sized(
                world,
                &self.catalog,
                plan.clone(),
                cargo.map(Into::into),
                pipe_diameter_mm,
            )?;
        }
        self.network = network;
        Ok(())
    }
    /// T1: whether a lot on its way (or a booked day) uses one of `links`.
    pub fn uses_links(&self, links: &[LinkId]) -> bool {
        self.in_flight
            .values()
            .any(|s| s.quote.legs.iter().any(|l| links.contains(&l.link)))
            || self
                .reservations
                .values()
                .any(|day| links.iter().any(|l| day.contains_key(l)))
    }
    /// T1: remove a demolished line: its links, then its nodes. Refused
    /// (`InUse`) while a lot on its way uses one of the links, and refused
    /// when stock lies at one of the nodes. Atomic.
    pub fn remove_line(
        &mut self,
        links: &[LinkId],
        nodes: &[NodeId],
    ) -> Result<(), LogisticsError> {
        if self.uses_links(links) {
            return Err(LogisticsError::InUse);
        }
        require(
            nodes
                .iter()
                .all(|n| !self.stock.contains_key(n) && !self.residue.contains_key(n)),
            "stock at a removed node",
        )?;
        let mut network = self.network.clone();
        network.remove_links(links)?;
        network.remove_nodes(nodes)?;
        self.network = network;
        Ok(())
    }
    /// Daily aggregate update has no camera or region visibility input.
    /// Returns arrivals in stable shipment-ID order.
    pub fn advance_day(&mut self) -> Result<Vec<u64>, LogisticsError> {
        let day = add(self.day, 1)?;
        let mut stock = self.stock.clone();
        let mut residue = self.residue.clone();
        let mut arrived = Vec::new();
        for (&id, shipment) in &self.in_flight {
            if shipment.arrival_day > day {
                continue;
            }
            let request = &shipment.quote.request;
            let loss = Grams(shipment.quote.handling_residue_grams);
            credit(
                stock.entry(request.to).or_default(),
                &request.cargo,
                Grams(request.amount.0 - loss.0),
            )?;
            credit(residue.entry(request.to).or_default(), &request.cargo, loss)?;
            arrived.push(id);
        }
        self.day = day;
        self.stock = stock;
        self.residue = residue;
        for id in &arrived {
            self.in_flight.remove(id);
        }
        self.reservations.retain(|&d, _| d >= day);
        // T1: the old coefficients go with the last lot quoted under them.
        if self
            .prior
            .as_ref()
            .is_some_and(|p| self.in_flight.keys().all(|&id| id >= p.before_shipment))
        {
            self.prior = None;
        }
        Ok(arrived)
    }
    pub fn conservation_audit(&self) -> Result<BTreeMap<String, CargoBalance>, LogisticsError> {
        let mut balances = BTreeMap::new();
        for c in &self.catalog.cargo {
            let sum = |inventories: &BTreeMap<NodeId, Inventory>| {
                inventories.values().try_fold(0, |n, i| {
                    add(n, i.get(&c.id).copied().unwrap_or_default().0)
                })
            };
            let in_transit = self
                .in_flight
                .values()
                .filter(|s| s.quote.request.cargo == c.id)
                .try_fold(0, |n, s| add(n, s.quote.request.amount.0))?;
            balances.insert(
                c.id.clone(),
                CargoBalance {
                    imported: self.ledger.imported.get(&c.id).copied().unwrap_or_default(),
                    at_nodes: Grams(sum(&self.stock)?),
                    in_transit: Grams(in_transit),
                    recovered_residue: Grams(sum(&self.residue)?),
                    exported: self.ledger.exported.get(&c.id).copied().unwrap_or_default(),
                },
            );
        }
        Ok(balances)
    }
    pub fn save_json(&self) -> Result<Vec<u8>, LogisticsError> {
        let bytes = serde_json::to_vec(&Save {
            version: SAVE_VERSION,
            state: self.clone(),
        })
        .map_err(|e| LogisticsError::Invalid(e.to_string()))?;
        require(bytes.len() <= MAX_SAVE_BYTES, "save exceeds 64 MiB")?;
        Ok(bytes)
    }
    pub fn load_json(bytes: &[u8]) -> Result<Self, LogisticsError> {
        require(bytes.len() <= MAX_SAVE_BYTES, "save exceeds 64 MiB")?;
        let mut saved: Save =
            serde_json::from_slice(bytes).map_err(|e| LogisticsError::Invalid(e.to_string()))?;
        if saved.version != SAVE_VERSION {
            return Err(LogisticsError::SaveVersion);
        }
        saved.state.validate()?;
        Ok(saved.state)
    }
    fn validate(&mut self) -> Result<(), LogisticsError> {
        self.catalog.canonicalize()?;
        self.network.rebuild(&self.catalog)?;
        if let Some(prior) = &mut self.prior {
            prior.catalog.canonicalize()?;
            require(
                prior.before_shipment <= self.next_shipment_id
                    && self.in_flight.keys().any(|&id| id < prior.before_shipment),
                "prior transport catalogue",
            )?;
        }
        require(self.next_shipment_id > 0, "next shipment id")?;
        for (&node, inventory) in self.stock.iter().chain(&self.residue) {
            require(self.network.nodes().contains_key(&node), "saved stock node")?;
            self.validate_inventory(inventory)?;
        }
        self.validate_inventory(&self.ledger.imported)?;
        self.validate_inventory(&self.ledger.exported)?;
        let mut expected = Reservations::new();
        for (&id, s) in &self.in_flight {
            require(
                id == s.id
                    && id < self.next_shipment_id
                    && s.departure_day <= self.day
                    && s.arrival_day > self.day
                    && s.quote.request.from != s.quote.request.to,
                "saved shipment chronology/id",
            )?;
            // T1: a saved lot may follow a detour around a full link, so the
            // saved legs are re-quoted link by link instead of re-routed.
            let legs: Vec<_> = s
                .quote
                .legs
                .iter()
                .map(|l| (l.link, l.from, l.to, l.container))
                .collect();
            let quote = self
                .network
                .quote_legs(self.quoted_with(id), &s.quote.request, &legs)?;
            require(quote == s.quote, "saved route metrics")?;
            require(
                Shipment::schedule(id, quote, s.departure_day)? == *s,
                "saved shipment schedule",
            )?;
            reserve(&self.network, s, &mut expected, self.day)?;
        }
        for (&day, links) in &self.reservations {
            require(day >= self.day, "past reservation")?;
            for (&id, &amount) in links {
                let link = self
                    .network
                    .links()
                    .get(&id)
                    .ok_or(LogisticsError::Missing("reserved link"))?;
                require(
                    amount.0 > 0 && amount.0 <= link.capacity_grams_per_day,
                    "saved capacity",
                )?;
            }
        }
        require(
            self.reservations == expected,
            "shipment reservations differ from schedule",
        )?;
        require(
            self.conservation_audit()?
                .values()
                .all(CargoBalance::is_balanced),
            "logistics material conservation",
        )
    }
    fn validate_inventory(&self, inventory: &Inventory) -> Result<(), LogisticsError> {
        for (cargo, mass) in inventory {
            self.catalog.cargo(cargo)?;
            require(mass.0 > 0, "zero saved stock entry")?;
        }
        Ok(())
    }
}

fn reserve(
    network: &Network,
    shipment: &Shipment,
    reservations: &mut Reservations,
    from_day: u64,
) -> Result<(), LogisticsError> {
    for (leg, &day) in shipment.quote.legs.iter().zip(&shipment.leg_entry_days) {
        if day < from_day {
            continue;
        }
        let links = reservations.entry(day).or_default();
        let used = links.entry(leg.link).or_default();
        let load = add(used.0, leg.load_grams)?;
        if load > network.links()[&leg.link].capacity_grams_per_day {
            return Err(LogisticsError::Capacity);
        }
        *used = Grams(load);
    }
    Ok(())
}
