//! ECON5 (docs/process/ECON5.md): the raw goods of the regional warehouse the
//! city's merchant buys — the logging camps' wood, the separating mines'
//! principal components and the whole-ore lots. What is sold leaves the
//! region: the wood in the works' `sold` account, the rest in `raw_sold`.
//! The price and the merchant's limits are the economy's (`raw_sale`).
use chemifacta_core::element::ElementTable;
use chemifacta_core::metallurgy::lot::species_molar_mass_formula;
use chemifacta_world::Region;

use super::works::{LotKey, WorksRefusal};
use super::{RegionalError, RegionalIndustry, Result, error, mass, merge, portion, subtract};
use crate::{RawGood, raw_sales_data};

/// Where a raw good lies in the warehouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawSource {
    /// A works item (the wood).
    Item(String),
    /// A separating mine's cargo.
    Depot(String),
    /// A whole-ore lot.
    Lot(LotKey),
}

impl RawSource {
    /// `item:<item>`, `depot:<cargo>` or `lot:<lot key>`.
    pub fn from_code(code: &str) -> Option<Self> {
        if let Some(item) = code.strip_prefix("item:") {
            return Some(Self::Item(item.into()));
        }
        if let Some(cargo) = code.strip_prefix("depot:") {
            return Some(Self::Depot(cargo.into()));
        }
        LotKey::from_code(code.strip_prefix("lot:")?).map(Self::Lot)
    }
}

/// A raw good as held: its mass and the part of it the price counts.
#[derive(Debug, Clone, PartialEq)]
pub struct RawHolding {
    pub code: String,
    /// The element counted (None: the whole mass).
    pub element: Option<String>,
    pub lot_kg: f64,
    pub counted_kg: f64,
}

fn refused(r: WorksRefusal) -> RegionalError {
    RegionalError::Works(r)
}

fn holding(good: &RawGood, lot_kg: f64, fraction: f64) -> RawHolding {
    RawHolding {
        code: good.code.clone(),
        element: good.element.clone(),
        lot_kg,
        counted_kg: lot_kg * fraction.clamp(0.0, 1.0),
    }
}

impl RegionalIndustry {
    /// What the warehouse holds at `source` of a raw good (refused when
    /// nothing, or no merchant buys it).
    pub fn raw_holding(&self, source: &RawSource) -> Result<RawHolding> {
        let data = raw_sales_data().map_err(RegionalError::Economy)?;
        let none = || refused(WorksRefusal::NoRawGoods);
        let elements = ElementTable::builtin().map_err(error)?;
        match source {
            RawSource::Item(item) => {
                let good = data.for_item(item).ok_or_else(none)?;
                let kg = self.works_item_kg(item)?;
                if kg <= 0.0 {
                    return Err(none());
                }
                Ok(holding(good, kg, 1.0))
            }
            RawSource::Depot(cargo) => {
                let good = data.for_cargo(cargo).ok_or_else(none)?;
                let stock = self.depot.get(cargo).ok_or_else(none)?;
                let ug = mass(stock)?;
                if ug == 0 {
                    return Err(none());
                }
                let fraction = match &good.element {
                    None => 1.0,
                    Some(element) => {
                        let atom = species_molar_mass_formula(element, &elements).map_err(error)?;
                        let mut counted = 0.0;
                        for (chemical, m) in stock.entries() {
                            let formula = chemical.formula();
                            let parsed =
                                chemifacta_core::formula::Formula::parse(formula, &elements)
                                    .map_err(error)?;
                            let atoms = parsed
                                .composition()
                                .iter()
                                .filter(|(e, _)| e.as_str() == element)
                                .map(|(_, n)| f64::from(*n))
                                .sum::<f64>();
                            counted += m.0 as f64 * atoms * atom
                                / species_molar_mass_formula(formula, &elements).map_err(error)?;
                        }
                        counted / ug as f64
                    }
                };
                Ok(holding(good, ug as f64 / 1e9, fraction))
            }
            RawSource::Lot(key) => {
                let held = self.warehouse_lot(key).ok_or_else(none)?;
                let good = data.for_material(&held.lot.material).ok_or_else(none)?;
                let ug = mass(&held.stock)?;
                if ug == 0 {
                    return Err(none());
                }
                let fraction = match &good.element {
                    None => 1.0,
                    Some(element) => {
                        let mol = held.lot.element_mol(&elements).map_err(error)?;
                        let atom = species_molar_mass_formula(element, &elements).map_err(error)?;
                        let total = held.lot.mass_kg(&elements).map_err(error)?;
                        mol.get(element).copied().unwrap_or(0.0) * atom / total
                    }
                };
                Ok(holding(good, ug as f64 / 1e9, fraction))
            }
        }
    }

    /// The freight, silver, of `kg` from where they lie to the city (the
    /// separating mines' cargos lie at the city already).
    pub fn raw_freight(&self, region: &Region, source: &RawSource, kg: f64) -> Result<u64> {
        let silver = match source {
            RawSource::Item(item) => self.item_to_city(region, item, kg)?.freight,
            RawSource::Depot(_) => 0.0,
            RawSource::Lot(key) => {
                let held = self
                    .warehouse_lot(key)
                    .ok_or_else(|| refused(WorksRefusal::NoRawGoods))?;
                let mut road = self.haul(region)?;
                let (from, city) = (road.at(held.place), road.city);
                road.per_kg(region, from, city)?
                    .ok_or_else(|| error("a place of the item has no road to the city"))?
                    * kg
            }
        };
        super::charge_value(silver)
    }

    /// `kg` of what lies at `source` leaves the region as sold (the economy
    /// is credited by the caller in the same operation).
    pub fn take_raw_for_sale(
        &mut self,
        region: &Region,
        source: &RawSource,
        kg: f64,
    ) -> Result<()> {
        let none = || refused(WorksRefusal::NoRawGoods);
        let ug = (kg * 1e9).round() as u128;
        match source {
            RawSource::Item(item) => self.take_item_kg_for_sale(region, item, kg),
            RawSource::Depot(cargo) => {
                let stock = self.depot.get(cargo).ok_or_else(none)?.clone();
                let total = mass(&stock)?;
                let taken = portion(&stock, ug.min(total), total)?;
                let mut rest = stock;
                subtract(&mut rest, &taken)?;
                merge(&mut self.raw_sold, &taken)?;
                if mass(&rest)? == 0 {
                    self.depot.remove(cargo);
                } else {
                    self.depot.insert(cargo.clone(), rest);
                }
                Ok(())
            }
            RawSource::Lot(key) => {
                let held = self.warehouse_lot(key).ok_or_else(none)?.clone();
                let total = mass(&held.stock)?;
                let ((taken, _), rest) = super::mine::issue_part(&held, ug.min(total))?;
                merge(&mut self.raw_sold, &taken)?;
                self.set_warehouse_lot(key, rest);
                Ok(())
            }
        }
    }

    /// ECON5: what was sold out of the warehouse's ores and cargos, kg.
    pub fn raw_sold_kg(&self) -> Result<f64> {
        Ok(mass(&self.raw_sold)? as f64 / 1e9)
    }
}
