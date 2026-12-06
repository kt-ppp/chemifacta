//! POLY1e (docs/design/pet1-petroleum-polymers.md 「POLY1e の質問への答え」,
//! docs/process/POLY1e.md): the rubber works (「ゴム工場」), run by
//! `chemifacta_core::rubber::works`.
//!
//! Each day it takes crude rubber from the warehouse (bought at the port),
//! sulphur from the city's merchants, coal for its engines, vulcanisers and
//! drying rooms, and washing water from the river. The crude is washed and
//! dried (what leaves, water and dirt, goes back to the river with the
//! washing water), milled with the sulphur and cured at the chosen measured
//! cure. The product is rubber goods or ebonite in the warehouse; a soft
//! rubber off the standard goes to the dump the same day. Cloth and
//! compounding materials are paid for but have no mass [simplification]; the
//! fuel and the throughput do not depend on the cure [simplification].
//!
//! It works the most of its size that the crude, the fuel, the river and the
//! day's funds allow [simplification: a short day is the same works at a
//! smaller flow].

use super::refining::{PlantSizeSettings, short_of};
use super::*;
use chemifacta_core::rubber::{
    Tables,
    works::{self as plant, Amounts, Cure, Grade, Unit},
};

use crate::rubber_import::RubberImportSettings;
use chemifacta_environment::Micrograms;
use chemifacta_industry::Material;

/// The warehouse material of crude rubber.
const CRUDE_MATERIAL: &str = "material.crude_rubber";
const SULPHUR_MATERIAL: &str = "material.merchant_chemical";
/// Relative tolerance of a day's element and unanalyzed-mass balance.
const BALANCE_TOLERANCE: f64 = 1e-9;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubberInputsSettings {
    pub coal_kg_per_kg: f64,
    pub wash_water_kg_per_kg: f64,
    pub other_materials_silver_per_kg: f64,
    pub sulfur_silver_per_kg: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubberWorksSettings {
    pub schema_version: u32,
    pub classification: String,
    pub rubber_works: PlantSizeSettings,
    pub inputs: RubberInputsSettings,
    pub import: RubberImportSettings,
}

impl RubberWorksSettings {
    pub fn bundled() -> Result<&'static Self> {
        static S: OnceLock<std::result::Result<RubberWorksSettings, String>> = OnceLock::new();
        S.get_or_init(|| {
            let s: RubberWorksSettings = toml::from_str(include_str!(
                "../../../../../data/economy/rubber-works.toml"
            ))
            .map_err(|e| e.to_string())?;
            let i = &s.inputs;
            if s.schema_version != 1
                || s.classification != "provisional"
                || !s.rubber_works.valid()
                || ![
                    i.coal_kg_per_kg,
                    i.wash_water_kg_per_kg,
                    i.other_materials_silver_per_kg,
                    i.sulfur_silver_per_kg,
                ]
                .iter()
                .all(|p| p.is_finite() && *p > 0.0)
            {
                return Err("invalid rubber works settings".into());
            }
            Ok(s)
        })
        .as_ref()
        .map_err(|e| error(e.clone()))
    }
}

/// The ledger and element table of the rubber chemistry, read once.
fn tables() -> Result<&'static Tables> {
    static T: OnceLock<std::result::Result<Tables, String>> = OnceLock::new();
    T.get_or_init(|| Tables::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| error(e.clone()))
}

/// A kg of crude through the works at `cure`.
pub fn rubber_unit(cure: Cure) -> Result<Unit> {
    plant::unit(cure, tables()?).map_err(|e| match e {
        chemifacta_core::rubber::RubberError::Refused(_) => {
            refusal(WorksRefusal::InvalidRubberWorks)
        }
        other => error(other),
    })
}

/// A rubber works' size and cure within what it can do.
pub(super) fn checked_rubber(grams_per_day: u64, cure: Cure) -> Result<()> {
    if !RubberWorksSettings::bundled()?
        .rubber_works
        .in_range(grams_per_day)
    {
        return Err(refusal(WorksRefusal::InvalidRubberRate));
    }
    if plant::node_of(cure).is_err() {
        return Err(refusal(WorksRefusal::InvalidRubberWorks));
    }
    Ok(())
}

/// A rubber works' setting: the cure (from the next day).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubberState {
    pub cure: Cure,
}

/// What kept a day short of the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RubberLimit {
    CrudeRubber,
    Fuel,
    Water,
    /// No road brings the sulphur from the city.
    SulfurRoad,
    /// The day's silver does not pay the sulphur, the materials and freight.
    Funds,
}

impl RubberLimit {
    pub fn code(self) -> &'static str {
        match self {
            Self::CrudeRubber => "crude_rubber",
            Self::Fuel => "fuel",
            Self::Water => "water",
            Self::SulfurRoad => "sulfur_road",
            Self::Funds => "funds",
        }
    }
    fn reason(self) -> WorksReason {
        match self {
            Self::CrudeRubber => WorksReason::NoCrudeRubber,
            Self::Fuel => WorksReason::NoFuel,
            Self::Water => WorksReason::NoWater,
            Self::SulfurRoad => WorksReason::NoSulfurRoad,
            Self::Funds => WorksReason::OperatingFunds,
        }
    }
}

/// A rubber works' running day, kg (water: t; money: silver).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubberRecord {
    /// Crude rubber taken, as imported.
    pub crude_kg: f64,
    pub sulphur_kg: f64,
    pub coal_kg: f64,
    pub water_t: f64,
    /// Water and dirt washed to the river.
    pub loss_kg: f64,
    pub goods_kg: f64,
    pub ebonite_kg: f64,
    /// Soft rubber off the standard, dumped.
    pub off_standard_kg: f64,
    /// Combined sulphur, percent of the extracted sample, and the
    /// coefficient of vulcanisation.
    pub combined_percent: f64,
    pub coefficient: f64,
    pub sulfur_silver: u64,
    /// Cloth and compounding materials (money only).
    pub materials_silver: u64,
    pub limit: Option<RubberLimit>,
}

impl RubberRecord {
    /// The day's purchases paid besides the freight.
    pub fn purchases_silver(&self) -> u64 {
        self.sulfur_silver + self.materials_silver
    }
}

/// The draws of a day.
struct RubberPlan {
    crude: ItemPlan,
    depot_sulfur_kg: f64,
    sulphur_kg: f64,
    sulfur_silver: u64,
    materials_silver: u64,
    coal_kg: f64,
    water_kg: f64,
    freight: f64,
}

/// A warehouse lot of rubber amounts.
fn rubber_lot(a: &Amounts, material: &str, origin: &str) -> Lot {
    let mut components = Vec::new();
    for (record, formula, mol) in [
        (
            plant::HYDROCARBON_RECORD,
            plant::HYDROCARBON_FORMULA,
            a.hydrocarbon_mol,
        ),
        (plant::BOUND_SULPHUR_RECORD, "S", a.bound_sulphur_mol),
        (plant::FREE_SULPHUR_RECORD, "S", a.free_sulphur_mol),
    ] {
        if mol > 0.0 {
            components.push(Component::Chemical {
                record: record.into(),
                formula: formula.into(),
                phase: "s".into(),
                mol,
            });
        }
    }
    for (label, kg) in plant::UNRESOLVED_LABELS
        .iter()
        .zip([a.albumen_kg, a.resin_kg, a.loss_kg])
    {
        if kg > 0.0 {
            components.push(Component::Unresolved {
                record: (*label).into(),
                mass_kg: kg,
            });
        }
    }
    Lot::new(material, origin, components)
}

/// Elements (mol) and unanalyzed masses (kg) of lots together.
fn balance_of(lots: &[&Lot]) -> Result<BTreeMap<String, f64>> {
    let mut out = BTreeMap::new();
    for lot in lots {
        for (e, n) in lot.element_mol(elements()?).map_err(error)? {
            *out.entry(e).or_default() += n;
        }
        for (r, kg) in lot.unresolved_kg() {
            *out.entry(format!("unresolved:{r}")).or_default() += kg;
        }
    }
    Ok(out)
}

fn audit(before: &[&Lot], after: &[&Lot]) -> Result<()> {
    let (a, b) = (balance_of(before)?, balance_of(after)?);
    for key in a.keys().chain(b.keys()) {
        let (x, y) = (
            a.get(key).copied().unwrap_or(0.0),
            b.get(key).copied().unwrap_or(0.0),
        );
        if (x - y).abs() > BALANCE_TOLERANCE * x.abs().max(y.abs()).max(1.0) {
            return Err(error(format!("rubber balance {key}: {x} -> {y}")));
        }
    }
    Ok(())
}

impl RegionalIndustry {
    /// The port's crude rubber arrives in the warehouse (its city).
    pub fn receive_crude_rubber(&mut self, micrograms: u128, day: u64) -> Result<()> {
        if micrograms == 0 {
            return Ok(());
        }
        let unit = plant::crude_unit(tables()?).map_err(error)?;
        let kg = micrograms as f64 / 1e9;
        let lot = rubber_lot(&unit.times(kg), CRUDE_MATERIAL, &format!("port-day-{day}"));
        self.works_account.inputs.add_lot(&lot)?;
        self.store_add_at(CRUDE_RUBBER, lot, None)
    }

    /// ECON2c: elemental sulfur held in the regional warehouse depot, kg.
    pub fn depot_sulfur_kg(&self) -> Result<f64> {
        let Some(stock) = self.depot.get(Material::Sulfur.cargo()) else {
            return Ok(0.0);
        };
        let s = Chemical::new("S", Phase::Solid)?;
        Ok(stock.mass(&s).0 as f64 / 1e9)
    }

    pub(super) fn take_depot_sulfur(&mut self, kg: f64) -> Result<f64> {
        if kg <= 0.0 {
            return Ok(0.0);
        }
        let Some(mut stock) = self.depot.get(Material::Sulfur.cargo()).cloned() else {
            return Ok(0.0);
        };
        let s = Chemical::new("S", Phase::Solid)?;
        let avail_ug = stock.mass(&s).0;
        let take_ug = ((kg * 1e9).round() as u128).min(avail_ug);
        if take_ug == 0 {
            return Ok(0.0);
        }
        let part = Stock::new([(s, Micrograms(take_ug))])?;
        super::super::subtract(&mut stock, &part)?;
        if mass(&stock)? == 0 {
            self.depot.remove(Material::Sulfur.cargo());
        } else {
            self.depot.insert(Material::Sulfur.cargo().into(), stock);
        }
        merge(&mut self.lots_issued, &part)?;
        Ok(take_ug as f64 / 1e9)
    }

    pub(super) fn rubber_works_ready(
        &self,
        _works: &Works,
    ) -> Result<std::result::Result<(), WorksReason>> {
        Ok(if self.works_item_kg(CRUDE_RUBBER)? > 0.0 {
            Ok(())
        } else {
            Err(WorksReason::NoCrudeRubber)
        })
    }

    /// The draws of a day of `grams` of crude rubber, or what falls short.
    #[allow(clippy::too_many_arguments)] // One day's shared accounts.
    fn rubber_day(
        &self,
        unit: &Unit,
        position: Position,
        grams: u64,
        road: &mut Haul,
        region: &Region,
        node: u32,
        available: u64,
    ) -> Result<std::result::Result<RubberPlan, RubberLimit>> {
        let inputs = &RubberWorksSettings::bundled()?.inputs;
        let kg = grams as f64 / 1000.0;
        let crude = self.plan_item(road, region, CRUDE_RUBBER, kg, position)?;
        if short_of(crude.kg, kg) {
            return Ok(Err(RubberLimit::CrudeRubber));
        }
        let sulphur_kg = unit.sulphur_kg * kg;
        let depot_sulfur_kg = self.depot_sulfur_kg()?.min(sulphur_kg);
        let merchant_sulfur_kg = (sulphur_kg - depot_sulfur_kg).max(0.0);
        let city = road.city;
        let Some(rate) = road.per_kg(region, city, position)? else {
            return Ok(Err(RubberLimit::SulfurRoad));
        };
        let mut freight = crude.freight + sulphur_kg * rate;
        let sulfur_silver = charge_value(merchant_sulfur_kg * self.input_prices()?.rubber_sulfur)?;
        let materials_silver = charge_value(kg * inputs.other_materials_silver_per_kg)?;
        let coal_kg = kg * inputs.coal_kg_per_kg;
        let Some((_, reach)) = self.fuel_supply(KilnFuel::Coal, road, region, position)? else {
            return Ok(Err(RubberLimit::Fuel));
        };
        if coal_kg > reach + 1e-6 {
            return Ok(Err(RubberLimit::Fuel));
        }
        freight += self
            .fuel_take(KilnFuel::Coal, coal_kg, road, region, position)?
            .freight();
        let water_kg = kg * inputs.wash_water_kg_per_kg;
        if water_kg + 1.0 > self.river_kg(node) {
            return Ok(Err(RubberLimit::Water));
        }
        if sulfur_silver + materials_silver + charge_value(freight)? > available {
            return Ok(Err(RubberLimit::Funds));
        }
        Ok(Ok(RubberPlan {
            crude,
            depot_sulfur_kg,
            sulphur_kg,
            sulfur_silver,
            materials_silver,
            coal_kg,
            water_kg,
            freight,
        }))
    }

    /// One day of a rubber works (see the module notes).
    pub(super) fn step_rubber_works(
        &mut self,
        works: &Works,
        day: u64,
        emissions: &mut Vec<chemifacta_environment::Emission>,
        at: Today<'_>,
    ) -> Result<std::result::Result<(WorksRecord, u64), WorksReason>> {
        let cure = works
            .rubber
            .as_ref()
            .ok_or_else(|| error("rubber works without state"))?
            .cure;
        let unit = rubber_unit(cure)?;
        let pos = works.position;
        let node = self.water_node_at_works(pos)?;
        let full = works.grams_per_day;
        let (plan, limit) = {
            let mut try_day = |grams: u64| {
                self.rubber_day(&unit, pos, grams, at.road, at.region, node, at.available)
            };
            match try_day(full)? {
                Ok(plan) => (plan, None),
                Err(mut short) => {
                    let (mut low, mut high) = (0, full);
                    let mut best = None;
                    while high - low > (full / 1_000_000).max(1) {
                        let mid = low + (high - low) / 2;
                        match try_day(mid)? {
                            Ok(plan) => {
                                low = mid;
                                best = Some(plan);
                            }
                            Err(s) => {
                                high = mid;
                                short = s;
                            }
                        }
                    }
                    match best {
                        Some(plan) => (plan, Some(short)),
                        None => return Ok(Err(short.reason())),
                    }
                }
            }
        };

        let crude = self
            .store_take_parts(CRUDE_RUBBER, &plan.crude.parts)?
            .ok_or_else(|| error("rubber works crude"))?;
        let kg = lot_kg(&crude)?;
        let need_sulfur_kg = unit.sulphur_kg * kg;
        let _depot_taken_kg = self.take_depot_sulfur(plan.depot_sulfur_kg.min(need_sulfur_kg))?;
        let sulphur = Lot::new(
            SULPHUR_MATERIAL,
            if plan.depot_sulfur_kg > 0.0 && plan.depot_sulfur_kg + 1e-9 >= need_sulfur_kg {
                "warehouse"
            } else {
                "merchant"
            },
            vec![Component::Chemical {
                record: plant::FREE_SULPHUR_RECORD.into(),
                formula: "S".into(),
                phase: "s".into(),
                mol: need_sulfur_kg / tables()?.molar_kg("S").map_err(error)?,
            }],
        );
        self.works_account.inputs.add_lot(&sulphur)?;
        let parcel = self.draw_river(node, plan.water_kg)?;

        let product = unit.product.times(kg);
        let loss = Amounts {
            loss_kg: unit.loss_kg * kg,
            ..Amounts::default()
        };
        let material = match unit.grade {
            Grade::Ebonite => chemifacta_core::rubber::EBONITE_RECORD,
            Grade::Goods | Grade::OffStandard => chemifacta_core::rubber::SOFT_RECORD,
        };
        let product = rubber_lot(&product, material, "rubber-works");
        let loss = rubber_lot(&loss, CRUDE_MATERIAL, "rubber-works");
        audit(&[&crude, &sulphur], &[&product, &loss])?;
        let (loss_kg, product_kg) = (lot_kg(&loss)?, lot_kg(&product)?);
        self.release_lot(
            works.id,
            "rubber-washings",
            ReleaseTo::River,
            pos,
            loss,
            day,
        )?;
        let mut outputs_kg = BTreeMap::new();
        match unit.grade {
            Grade::Goods => {
                outputs_kg.insert(RUBBER_GOODS.to_owned(), product_kg);
                self.store_add_at(RUBBER_GOODS, product, Some(pos))?;
            }
            Grade::Ebonite => {
                outputs_kg.insert(EBONITE.to_owned(), product_kg);
                self.store_add_at(EBONITE, product, Some(pos))?;
            }
            Grade::OffStandard => {
                self.release_lot(
                    works.id,
                    "off-standard-rubber",
                    ReleaseTo::Land,
                    pos,
                    product,
                    day,
                )?;
            }
        }
        let draw = self.fuel_take(KilnFuel::Coal, plan.coal_kg, at.road, at.region, pos)?;
        let coal = self
            .take_fuel(&draw)?
            .ok_or_else(|| error("rubber works coal"))?;
        let coal_kg = lot_kg(&coal)?;
        self.burn_fuel(works, KilnFuel::Coal, &coal, day, emissions)?;
        let water_t = self.return_river(
            works,
            node,
            parcel,
            0.0,
            "rubber-washing-water",
            day,
            emissions,
        )?;

        let of = |grade: Grade| {
            if unit.grade == grade { product_kg } else { 0.0 }
        };
        let record = RubberRecord {
            crude_kg: kg,
            sulphur_kg: unit.sulphur_kg * kg,
            coal_kg,
            water_t,
            loss_kg,
            goods_kg: of(Grade::Goods),
            ebonite_kg: of(Grade::Ebonite),
            off_standard_kg: of(Grade::OffStandard),
            combined_percent: unit.combined_percent,
            coefficient: unit.coefficient,
            sulfur_silver: plan.sulfur_silver,
            materials_silver: plan.materials_silver,
            limit,
        };
        debug_assert!((record.sulphur_kg - plan.sulphur_kg).abs() <= 1e-6 * plan.sulphur_kg);
        Ok(Ok((
            WorksRecord {
                input_kg: kg,
                outputs_kg,
                rubber: Some(record),
                ..WorksRecord::empty(day)
            },
            charge_value(plan.freight)?,
        )))
    }

    // ------------------------------------------------------- the player's

    /// 「見積もる」 for a rubber works.
    pub fn quote_rubber_works(
        &self,
        economy: &crate::Economy,
        position: Position,
        grams_per_day: u64,
        cure: Cure,
    ) -> Result<WorksQuote> {
        checked_rubber(grams_per_day, cure)?;
        self.check_land(position)?;
        let size = &RubberWorksSettings::bundled()?.rubber_works;
        let mut quote = self.electric_quote(
            economy,
            WorksKind::RubberWorks,
            position,
            size.construction_silver(grams_per_day)?,
            size.crew(grams_per_day),
        )?;
        quote.grams_per_day = grams_per_day;
        quote.rubber = Some(cure);
        Ok(quote)
    }

    /// 「建設する」 for a rubber works.
    pub fn build_rubber_works_in(
        &mut self,
        region: &Region,
        position: Position,
        grams_per_day: u64,
        cure: Cure,
        economy: &mut crate::Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_rubber_works(economy, position, grams_per_day, cure)?;
        self.insert_quoted_works(region, economy, ledger_region, false, quote)
    }

    /// A rubber works' cure (from the next day).
    pub fn set_rubber_works(&mut self, id: u64, cure: Cure) -> Result<()> {
        let works = self.works_mut(id)?;
        checked_rubber(works.grams_per_day, cure)?;
        works
            .rubber
            .as_mut()
            .ok_or_else(|| refusal(WorksRefusal::InvalidRubberWorks))?
            .cure = cure;
        Ok(())
    }
}
