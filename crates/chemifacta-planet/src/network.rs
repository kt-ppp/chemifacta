//! Inter-region freight (地域間輸送). Routes come from the planet
//! configuration; containers, loading factors, compatibility, freight rates
//! and daily capacity come from the M11 catalogue through its public API.
use std::collections::BTreeMap;

use chemifacta_economy::regional::ShipmentSource;
use chemifacta_environment::Stock;
use chemifacta_logistics::{Catalog, Container, Grams};
use serde::{Deserialize, Serialize};

use crate::{PlanetConfig, PlanetError, RegionNumber, Result, RouteKind, ensure};

/// A priced, capacity-checked inter-region shipment before dispatch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipmentQuote {
    pub route: u32,
    pub from: RegionNumber,
    pub to: RegionNumber,
    pub kind: RouteKind,
    pub cargo: String,
    pub container: Container,
    /// Freight mass proxy (g, rounded up from the physical lot).
    pub amount_grams: u64,
    /// Cargo mass / container load factor (M11 nominal load).
    pub nominal_load_grams: u64,
    pub distance_km: u32,
    pub days: u64,
    pub cost_silver: u64,
    pub departure_day: u64,
    pub arrival_day: u64,
}

/// A physical lot travelling between regions. It belongs to no region's
/// inventory until arrival and is part of the planet conservation audit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterRegionShipment {
    pub id: u64,
    pub quote: ShipmentQuote,
    pub source: ShipmentSource,
    pub lot: Stock,
}

/// Recent arrival, for the day report (「{地域名} から {品目} {量} kg が届きました」).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub shipment: u64,
    pub from: RegionNumber,
    pub to: RegionNumber,
    pub cargo: String,
    pub micrograms: u128,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterRegionNetwork {
    shipments: BTreeMap<u64, InterRegionShipment>,
    next_id: u64,
}

impl InterRegionNetwork {
    pub fn shipments(&self) -> &BTreeMap<u64, InterRegionShipment> {
        &self.shipments
    }
    /// Quote `amount_grams` of `cargo` departing today. `catalog` is the
    /// source region's M11 catalogue (bundled cargo plus process cargo).
    #[allow(clippy::too_many_arguments)] // Explicit public quote inputs.
    pub fn quote(
        &self,
        config: &PlanetConfig,
        catalog: &Catalog,
        from: RegionNumber,
        to: RegionNumber,
        kind: RouteKind,
        cargo: &str,
        amount_grams: u64,
        departure_day: u64,
    ) -> Result<ShipmentQuote> {
        ensure(
            amount_grams > 0 && amount_grams <= 1_000_000_000_000_000,
            "shipment mass range",
        )?;
        let route = config
            .routes
            .iter()
            .filter(|r| r.kind == kind && r.joins(from, to))
            .min_by_key(|r| r.id)
            .ok_or(PlanetError::NoRoute { from, to, kind })?;
        let kind_definition = config.route_kind(kind)?;
        let definition = catalog.cargo(cargo)?;
        if let Some(reason) = catalog.incompatibility(definition, kind_definition.m11_mode) {
            return Err(PlanetError::IncompatibleCargo {
                cargo: cargo.into(),
                kind,
                reason,
            });
        }
        let mode = catalog.mode(kind_definition.m11_mode)?;
        let amount = Grams(amount_grams);
        let length_mm = u64::from(route.distance_km) * 1_000_000;
        // M11's choice on a link: the cheapest compatible container, ties by
        // container order. Inter-region roads have no grade surcharge.
        let mut best: Option<(u64, Container, u64)> = None;
        for rule in catalog.compatible_rules(definition, kind_definition.m11_mode) {
            ensure(
                rule.handling_residue(amount, length_mm)?.0 == 0,
                "inter-region freight with handling residue is not supported (W1)",
            )?;
            let load = rule.nominal_load(amount)?.0;
            let cost = u128::from(load)
                .checked_mul(u128::from(route.distance_km))
                .and_then(|n| n.checked_mul(u128::from(mode.cost_microcredits_per_kg_km)))
                .ok_or(PlanetError::Overflow)?
                .div_ceil(1_000_000_000);
            let cost = u64::try_from(cost).map_err(|_| PlanetError::Overflow)?;
            if best.is_none_or(|(c, k, _)| (cost, rule.container) < (c, k)) {
                best = Some((cost, rule.container, load));
            }
        }
        let (cost_silver, container, nominal_load_grams) =
            best.ok_or(PlanetError::Missing("compatible container"))?;
        let used = self
            .shipments
            .values()
            .filter(|s| s.quote.route == route.id && s.quote.departure_day == departure_day)
            .try_fold(0u64, |n, s| n.checked_add(s.quote.nominal_load_grams))
            .ok_or(PlanetError::Overflow)?;
        if u128::from(used) + u128::from(nominal_load_grams)
            > u128::from(mode.capacity_grams_per_day)
        {
            return Err(PlanetError::Capacity);
        }
        let days = u64::from(route.distance_km)
            .div_ceil(u64::from(kind_definition.speed_km_per_day))
            .max(1);
        Ok(ShipmentQuote {
            route: route.id,
            from,
            to,
            kind,
            cargo: cargo.into(),
            container,
            amount_grams,
            nominal_load_grams,
            distance_km: route.distance_km,
            days,
            cost_silver,
            departure_day,
            arrival_day: departure_day
                .checked_add(days)
                .ok_or(PlanetError::Overflow)?,
        })
    }
    pub(crate) fn insert(
        &mut self,
        quote: ShipmentQuote,
        source: ShipmentSource,
        lot: Stock,
    ) -> Result<u64> {
        let id = self.next_id.checked_add(1).ok_or(PlanetError::Overflow)?;
        self.next_id = id;
        self.shipments.insert(
            id,
            InterRegionShipment {
                id,
                quote,
                source,
                lot,
            },
        );
        Ok(id)
    }
    /// Remove every shipment due on or before `day`, in shipment-id order.
    pub(crate) fn take_arrivals(&mut self, day: u64) -> Vec<InterRegionShipment> {
        let due: Vec<_> = self
            .shipments
            .values()
            .filter(|s| s.quote.arrival_day <= day)
            .map(|s| s.id)
            .collect();
        due.into_iter()
            .filter_map(|id| self.shipments.remove(&id))
            .collect()
    }
    pub(crate) fn validate(&self, config: &PlanetConfig, today: u64) -> Result<()> {
        for (id, s) in &self.shipments {
            let q = &s.quote;
            ensure(
                *id == s.id
                    && *id <= self.next_id
                    && q.departure_day <= today
                    && q.arrival_day > today
                    && q.arrival_day == q.departure_day + q.days
                    && config
                        .routes
                        .iter()
                        .any(|r| r.id == q.route && r.kind == q.kind && r.joins(q.from, q.to))
                    && u128::from(q.amount_grams) == s.lot.total()?.0.div_ceil(1_000_000)
                    && s.lot.total()?.0 > 0,
                "inter-region shipment",
            )?;
        }
        Ok(())
    }
}
