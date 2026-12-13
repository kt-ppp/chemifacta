//! PH1b (docs/design/ph1-phases.md, docs/process/PH1.md 5.2): taking goods
//! out of a region's warehouse to carry them to the delivery place of a great
//! work in that region's city.
//!
//! The same road as 「市場で売る」, but nothing goes to the market: the goods
//! leave the region for outside the world (factory products and depot goods by
//! `product_exports`, works items by the `sold` side of the works account),
//! and the caller counts them when they arrive.
//!
//! - Factory products (salt, soda ash): the depot's lot first (it already lies
//!   in the city), then the factory warehouses with the cheapest road first,
//!   routed by M11 as a market lot is.
//! - Works items: from the places of the cheapest cart-road haul, as a sale.
//! - The days on the road are the road's time rounded up to whole days, at
//!   least one.
//! - A quality condition is read on the dry basis: the named solid over the
//!   lot's mass less its water. The receiver reads the lot's true composition
//!   [simplification: no error of an assay, unlike the order clients]. A
//!   factory warehouse or depot lot that fails stays where it is.
use std::collections::BTreeMap;

use chemifacta_environment::{Chemical, Phase, Stock};
use chemifacta_logistics::{FreightRequest, Grams, LogisticsError, Network, NodeId, RouteMetric};
use chemifacta_world::Region;

use super::{ExplosiveKind, GLASS, is_item, lot_kg};
use crate::regional::{
    FactoryProduct, RegionalError, RegionalIndustry, Result, error, mass, merge, portion, subtract,
};

const SECONDS_PER_DAY: u64 = 86_400;

/// What a great work takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CityGood<'a> {
    /// A factory product (salt or soda ash): factory warehouses and depot.
    Product(FactoryProduct),
    /// A works item of the warehouse (`works::ITEMS`).
    Item(&'a str),
}

impl<'a> CityGood<'a> {
    /// The good of a data code: `salt`, `soda_ash` or a works item (powder
    /// and dynamite, kept in magazines, are not deliverable).
    pub fn from_code(code: &'a str) -> Option<Self> {
        match code {
            "salt" => Some(Self::Product(FactoryProduct::Salt)),
            "soda_ash" => Some(Self::Product(FactoryProduct::SodaAsh)),
            item if is_item(item) && ExplosiveKind::from_code(item).is_none() => {
                Some(Self::Item(item))
            }
            _ => None,
        }
    }
    /// Whether a dry-basis quality condition can be read on this good.
    pub fn has_grade(self) -> bool {
        matches!(
            self,
            Self::Product(FactoryProduct::Salt | FactoryProduct::SodaAsh)
        )
    }
}

/// What the warehouse holds of a good.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CityStock {
    pub held_ug: u64,
    /// The part whose lots meet the quality condition.
    pub passing_ug: u64,
    /// The best dry-basis fraction of any lot (None without a condition).
    pub best_fraction: Option<f64>,
}

/// One lot taken for the city.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CityDelivery {
    pub micrograms: u64,
    pub freight_silver: u64,
    /// Days on the road (at least one).
    pub days: u64,
    /// Whether a source with the good had no road to the city today.
    pub no_road: bool,
}

fn days_of(seconds: u64) -> u64 {
    seconds.div_ceil(SECONDS_PER_DAY).max(1)
}

fn ug(value: u128) -> Result<u64> {
    u64::try_from(value).map_err(|_| error("delivery amount overflow"))
}

/// The named solid's share of the lot's dry mass (None: no dry mass).
fn dry_fraction(stock: &Stock, product: FactoryProduct) -> Result<Option<f64>> {
    let formula = match product {
        FactoryProduct::Salt => "NaCl",
        FactoryProduct::SodaAsh => "Na2CO3",
        FactoryProduct::SulfuricAcid => return Err(error("no dry grade for a liquid product")),
    };
    let target = stock.mass(&Chemical::new(formula, Phase::Solid)?).0;
    let water: u128 = [Phase::Liquid, Phase::Solid, Phase::Aqueous, Phase::Gas]
        .into_iter()
        .map(|phase| Ok::<_, RegionalError>(stock.mass(&Chemical::new("H2O", phase)?).0))
        .sum::<Result<u128>>()?;
    let dry = mass(stock)?.saturating_sub(water);
    Ok((dry > 0).then(|| target as f64 / dry as f64))
}

fn passes(fraction: Option<f64>, min_fraction: Option<f64>) -> bool {
    match min_fraction {
        None => true,
        Some(min) => fraction.is_some_and(|f| f >= min),
    }
}

impl RegionalIndustry {
    /// The depot lot and the factory warehouses of `product`, with their
    /// stock: (None for the depot, else the factory).
    fn product_sources(&self, product: FactoryProduct) -> Result<Vec<(Option<u64>, &Stock)>> {
        let mut sources = Vec::new();
        if let Some(stock) = self.depot.get(product.cargo())
            && mass(stock)? > 0
        {
            sources.push((None, stock));
        }
        for (id, stock) in &self.warehouse {
            if self
                .factories
                .get(id)
                .is_some_and(|f| f.product() == product)
                && mass(stock)? > 0
            {
                sources.push((Some(*id), stock));
            }
        }
        Ok(sources)
    }

    /// What the warehouse holds of `good` today.
    pub fn city_stock(&self, good: CityGood, min_fraction: Option<f64>) -> Result<CityStock> {
        let mut held = 0u128;
        let mut passing = 0u128;
        let mut best: Option<f64> = None;
        match good {
            CityGood::Product(product) => {
                for (_, stock) in self.product_sources(product)? {
                    let amount = mass(stock)?;
                    let fraction = match min_fraction {
                        Some(_) => dry_fraction(stock, product)?,
                        None => None,
                    };
                    held += amount;
                    if passes(fraction, min_fraction) {
                        passing += amount;
                    }
                    if let Some(f) = fraction {
                        best = Some(best.map_or(f, |b: f64| b.max(f)));
                    }
                }
            }
            CityGood::Item(item) => {
                held = (self.works_item_kg(item)? * 1e9).floor() as u128;
                passing = held;
            }
        }
        Ok(CityStock {
            held_ug: ug(held)?,
            passing_ug: ug(passing)?,
            best_fraction: best,
        })
    }

    /// Take up to `max_ug` of `good` for the city. None when there is nothing
    /// that can go today (none held, none passing or no road); the caller
    /// tells which by `city_stock`. A failed call may leave the runtime
    /// partly changed: the caller works on a copy (`World::with_region`).
    pub fn take_for_city(
        &mut self,
        region: &Region,
        good: CityGood,
        max_ug: u64,
        min_fraction: Option<f64>,
    ) -> Result<CityDelivery> {
        let mut out = CityDelivery {
            days: 1,
            ..CityDelivery::default()
        };
        if max_ug == 0 {
            return Ok(out);
        }
        match good {
            CityGood::Product(product) => {
                self.take_product_for_city(region, product, max_ug, min_fraction, &mut out)?
            }
            CityGood::Item(item) => self.take_item_for_city(region, item, max_ug, &mut out)?,
        }
        Ok(out)
    }

    fn take_product_for_city(
        &mut self,
        region: &Region,
        product: FactoryProduct,
        max_ug: u64,
        min_fraction: Option<f64>,
        out: &mut CityDelivery,
    ) -> Result<()> {
        // (cost per gram, factory) of the passing sources with a road; the
        // depot lies in the city.
        let mut sources: Vec<(f64, Option<u64>)> = Vec::new();
        let mut road: Option<(Network, NodeId)> = None;
        for (factory, stock) in self.product_sources(product)? {
            if let Some(min) = min_fraction
                && !passes(dry_fraction(stock, product)?, Some(min))
            {
                continue;
            }
            let Some(id) = factory else {
                sources.push((0.0, None));
                continue;
            };
            if road.is_none() {
                road = Some((self.freight_network(region)?, self.warehouse_node(region)?));
            }
            let (network, city) = road.as_ref().ok_or_else(|| error("no road network"))?;
            let grams = ug(mass(stock)?.div_ceil(1_000_000))?;
            match self.product_route(network, *city, id, product, grams)? {
                Some((silver, _)) => sources.push((silver as f64 / grams as f64, Some(id))),
                None => out.no_road = true,
            }
        }
        sources.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, factory) in sources {
            let left = max_ug - out.micrograms;
            if left == 0 {
                break;
            }
            let Some(id) = factory else {
                let taken = self.take_depot_for_city(product.cargo(), left)?;
                out.micrograms += taken;
                continue;
            };
            let before = mass(&self.warehouse[&id])?;
            let amount = before.min(u128::from(left));
            // Less than the chemicals of the lot in µg would round to nothing.
            if amount < 1_000 {
                continue;
            }
            self.take_warehouse_micrograms(id, product.component(), amount)?;
            let taken = ug(before - mass(&self.warehouse[&id])?)?;
            let (network, city) = road.as_ref().ok_or_else(|| error("no road network"))?;
            let grams = taken.div_ceil(1_000_000);
            let (silver, seconds) = self
                .product_route(network, *city, id, product, grams)?
                .ok_or(RegionalError::Logistics(LogisticsError::NoRoute))?;
            out.micrograms += taken;
            out.freight_silver = out
                .freight_silver
                .checked_add(silver)
                .ok_or_else(|| error("freight overflow"))?;
            out.days = out.days.max(days_of(seconds));
        }
        Ok(())
    }

    /// (silver, seconds) of carrying `grams` of a factory's product to the
    /// city (None: no road today).
    fn product_route(
        &self,
        network: &Network,
        city: NodeId,
        factory: u64,
        product: FactoryProduct,
        grams: u64,
    ) -> Result<Option<(u64, u64)>> {
        let site = self
            .factories
            .get(&factory)
            .ok_or_else(|| error("missing factory"))?
            .site;
        // A factory on the city's own node delivers without an M11 trip (W3).
        if site == city {
            return Ok(Some((0, 0)));
        }
        let request = FreightRequest {
            from: site,
            to: city,
            cargo: product.cargo().into(),
            amount: Grams(grams.max(1)),
            metric: RouteMetric::Cost,
        };
        match network.route(self.logistics.catalog(), &request) {
            Ok(q) => Ok(Some((
                q.cost_microcredits.div_ceil(1_000_000),
                q.duration_seconds,
            ))),
            Err(LogisticsError::NoRoute) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Part of the depot's lot of `cargo` leaves the world.
    fn take_depot_for_city(&mut self, cargo: &str, max_ug: u64) -> Result<u64> {
        let Some(held) = self.depot.get(cargo).cloned() else {
            return Ok(0);
        };
        let total = mass(&held)?;
        let amount = total.min(u128::from(max_ug));
        if amount < 1_000 {
            return Ok(0);
        }
        let lot = if amount == total {
            held.clone()
        } else {
            portion(&held, amount, total)?
        };
        let mut rest = held;
        subtract(&mut rest, &lot)?;
        let mut exports = self.product_exports.clone();
        merge(&mut exports, &lot)?;
        if mass(&rest)? == 0 {
            self.depot.remove(cargo);
        } else {
            self.depot.insert(cargo.to_owned(), rest);
        }
        self.product_exports = exports;
        ug(mass(&lot)?)
    }

    fn take_item_for_city(
        &mut self,
        region: &Region,
        item: &str,
        max_ug: u64,
        out: &mut CityDelivery,
    ) -> Result<()> {
        let held = self.works_item_kg(item)?;
        if held <= 0.0 {
            return Ok(());
        }
        let kg = (max_ug as f64 / 1e9).min(held);
        let mut road = self.haul(region)?;
        let city = road.city;
        let plan = self.plan_item(&mut road, region, item, kg, city)?;
        out.no_road = plan.kg < kg * (1.0 - 1e-12);
        if plan.kg <= 0.0 {
            return Ok(());
        }
        let mut seconds = 0;
        for (place, _) in &plan.parts {
            let from = road.at(*place);
            seconds = seconds.max(
                road.seconds(region, from, city)?
                    .ok_or(RegionalError::Logistics(LogisticsError::NoRoute))?,
            );
        }
        let Some(lot) = self.store_take_parts(item, &plan.parts)? else {
            return Ok(());
        };
        let taken_kg = lot_kg(&lot)?;
        self.works_account.sold.add_lot(&lot)?;
        if item == GLASS {
            self.scale_glass_grades()?;
        }
        out.micrograms = (taken_kg * 1e9).round() as u64;
        out.freight_silver = crate::regional::charge_value(plan.freight)?;
        out.days = days_of(seconds);
        Ok(())
    }

    /// The glass grade pool follows the glass left in the warehouse, evenly.
    fn scale_glass_grades(&mut self) -> Result<()> {
        let total = self.works_item_kg(GLASS)?;
        let sum: f64 = self.glass_grades.values().sum();
        if total <= 0.0 || sum <= 0.0 {
            self.glass_grades = BTreeMap::new();
            return Ok(());
        }
        let k = total / sum;
        for kg in self.glass_grades.values_mut() {
            *kg *= k;
        }
        self.glass_grades.retain(|_, kg| *kg > 0.0);
        Ok(())
    }
}
