use std::collections::BTreeMap;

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
}

#[derive(Serialize, Deserialize)]
struct Save {
    version: u32,
    state: LogisticsState,
}

impl LogisticsState {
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
        })
    }
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
    pub fn network(&self) -> &Network {
        &self.network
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
    /// No automatic waiting or splitting; caller may retry on a later day.
    pub fn dispatch(&mut self, request: &FreightRequest) -> Result<u64, LogisticsError> {
        require(
            request.from != request.to,
            "dispatch requires different endpoints",
        )?;
        if self.amount(request.from, &request.cargo).0 < request.amount.0 {
            return Err(LogisticsError::Insufficient);
        }
        let quote = self.network.route(&self.catalog, request)?;
        let shipment = Shipment::schedule(self.next_shipment_id, quote, self.day)?;
        let next = add(self.next_shipment_id, 1)?;
        let mut reservations = self.reservations.clone();
        reserve(&self.network, &shipment, &mut reservations, self.day)?;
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
            let quote = self.network.route(&self.catalog, &s.quote.request)?;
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
