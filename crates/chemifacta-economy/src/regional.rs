//! Integrated regional production. Physical water belongs exclusively to M13;
//! M11 inventories are freight mass proxies for the exact chemical lots here.
//! Capacity/staffing are explicit engineering estimates, separate from chemistry.
mod brine;
mod chamber_nox;
mod salt;
pub use brine::{AnalyzedBrine, analyzed_brine_design, design_from_knowledge};
pub use salt::{
    CRUST_SALT_PROVENANCE, LocalTraditionalSalt, MERCHANT_SALT_PROVENANCE, MerchantSalt,
    SaltworksComparison, SaltworksSite, SaltworksSiteEstimate, dissolved_salt_design,
    local_traditional_salt, merchant_salt_feed_design, saltworks_quote_metrics,
    sulfate_salt_design,
};
pub mod capacity;
pub mod haul;
mod merchant;
pub mod raw;
pub use merchant::MerchantRecord;
pub mod mine;
pub mod operation;
pub mod petroleum;
pub mod transport;
pub mod works;
use crate::{Economy, EconomyError, LedgerCategory, MerchantBook, MerchantChemical};
pub use capacity::{CapacityEvaluation, CapacitySettings, FactorySize};
use chemifacta_core::ammonia_recovery::{
    ABSORBER_STAGE_EFFICIENCY, RecoveryConditions, STRIPPER_STAGE_EFFICIENCY,
};
pub use chemifacta_core::brine_purification::PurificationSettings;
use chemifacta_environment::{
    Chemical, DayForcing, Emission, Environment, Micrograms, Phase, Point, Release, Stock,
};
use chemifacta_industry::{
    Costs, Evaluator, Material, Origin, ProcessPlan, Terminal, classify, public::PublicScenario,
};
pub use mine::{
    MINE_ID_BASE, Mine, MineDay, MineQuote, MineReason, MineRefusal, MineSettings, MineStatus,
    MineTransit, MiningMethod, RateChange, mineral_material, mining_method,
};
pub use petroleum::{
    BedPit, DrillQuote, OilTank, OilWell, PETROLEUM_ID_BASE, PetroleumReason, PetroleumRefusal,
    PetroleumStatus, PetroleumWorks, PitQuote, Rig, RockPile, WellQuote,
};

pub use chemifacta_industry::saltworks::SaltworksConditions;
pub use chemifacta_lab::sulfuric_acid::LeadChamberPilotConditions;
use chemifacta_lab::sulfuric_acid::PILOT_SULFUR_KG_PER_DAY;
use chemifacta_logistics::{
    FreightRequest, Grams as FreightGrams, LogisticsState, NodeId, RouteMetric, RouteQuote,
};
use chemifacta_process::{
    ProcessModel,
    lead_chamber::LeadChamberSettings,
    soda::{LocationLoad, SodaRoute, SodaSettings},
};
use chemifacta_world::{
    Facility, Grams, LakeId, MassInventory, Position, Region, Site, SiteId, SiteKind, Substance,
    SurveyReport, SurveyTarget, WaterLiters, WaterParcel,
};
pub use operation::{
    FactoryReason, IntakeMap, IntakeOption, OperationSettings, WaterLot, WaterSourceKind,
    default_intake,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use transport::{LINE_ID_BASE, Line, LineFlow, LineKind, LineQuote};

pub type Result<T> = std::result::Result<T, RegionalError>;

/// PERF3 2-A [簡略化: calculation resolution of the daily batch recipe]. A
/// works (ammonia, sulfate, saltworks) solves its daily recipe from the raw
/// feed it holds, per kg of that feed's NaCl, and keeps the recipe while
/// every constituent `i` stays within this share of the basis (1 kg per kg
/// NaCl) or of its own ratio, whichever is larger:
/// `|held_i - recipe_i| <= RECIPE_TOLERANCE * max(held_i, recipe_i, 1)`,
/// i.e. a change of up to 1 g per kg NaCl (more for a constituent above
/// 1 kg per kg NaCl). A lake moves about 1e-6 a day and the works' own
/// effluent returns as traces (CaCO3, Mg(OH)2, NH3 below 1e-5 kg per kg
/// NaCl); re-solving the flowsheet for them changes no reagent or cost
/// noticeably (Mg 1 g per kg NaCl takes about 3 g lime per kg NaCl).
///
/// Nothing is made or lost (AGENTS.md 8 (7), (8)): the daily lot is always
/// taken from the held stock, the outputs are the recipe's balanced
/// solution, and what arrives beyond the recipe stays owned in the port. A
/// surplus is bounded ([`recipe_surplus_exceeded`]); a lot the stock cannot
/// supply, and (ammonia works) a lot that would overshoot the held residual
/// charge, are re-solved the same day. The daily audit checks every day.
const RECIPE_TOLERANCE: f64 = 1e-3;
/// The recipes' common basis: 1 kg per kg of the raw feed's NaCl.
const RECIPE_BASIS: f64 = 1.0;

/// Whether one ratio (kg per kg NaCl) of the held feed, `held`, left the
/// recipe's, `recipe`, by more than [`RECIPE_TOLERANCE`] (see there) and by
/// more than the boundary's integer `rounding` (ug) of `nacl` ug of NaCl.
fn recipe_changed(held: f64, recipe: f64, nacl: f64, rounding: f64) -> bool {
    let d = (held - recipe).abs();
    d * nacl > rounding && d > RECIPE_TOLERANCE * held.abs().max(recipe.abs()).max(RECIPE_BASIS)
}

/// The surplus bound of [`RECIPE_TOLERANCE`]: whether the held feed's
/// `nacl` ug of NaCl carry more of a constituent than the recipe's share
/// (`(held - recipe) * nacl` ug) by over the tolerance of one day's intake,
/// `RECIPE_TOLERANCE * max(held, recipe, RECIPE_BASIS) * daily_nacl` ug (the
/// basis's 1 g per kg of a day's NaCl, or 0.1 % of a day's amount of a
/// constituent above the basis, such as a saltworks' water; and over
/// `rounding`). A constituent that arrives faster than the recipe takes it
/// would otherwise collect in the port without bound.
fn recipe_surplus_exceeded(
    held: f64,
    recipe: f64,
    nacl: f64,
    daily_nacl: f64,
    rounding: f64,
) -> bool {
    let surplus = (held - recipe) * nacl;
    surplus > rounding
        && surplus > RECIPE_TOLERANCE * held.abs().max(recipe.abs()).max(RECIPE_BASIS) * daily_nacl
}

#[cfg(test)]
mod recipe_rule {
    use super::*;

    /// PERF3 2-A: a trace (below 1 g per kg NaCl) does not re-solve however
    /// fast it grows; a constituent above it changes beyond 0.1 % of itself.
    #[test]
    fn the_recipe_tolerance_is_a_share_of_the_nacl_basis() {
        let nacl = 1.5e12; // 1.5 t of NaCl held, in ug
        let rounding = 16.0 * 30.0;
        // CaCO3 from the works' own effluent: 1e-6 -> 9e-4 kg per kg NaCl.
        assert!(!recipe_changed(9e-4, 1e-6, nacl, rounding));
        assert!(recipe_changed(1.2e-3, 1e-6, nacl, rounding));
        // MgCl2 at 0.339 kg per kg NaCl: 0.2 % (0.68 g) kept, 0.4 % re-solved.
        assert!(!recipe_changed(0.339 * 1.002, 0.339, nacl, rounding));
        assert!(recipe_changed(0.339 * 1.004, 0.339, nacl, rounding));
        // Water of a salt feed (above the basis): 0.1 % of itself.
        assert!(!recipe_changed(3.6 * 1.0009, 3.6, nacl, rounding));
        assert!(recipe_changed(3.6 * 1.0011, 3.6, nacl, rounding));
        // Nothing below the held stock's own ug rounding.
        assert!(!recipe_changed(1.0, 0.0, 400.0, rounding));
    }

    /// PERF3 2-A: a surplus over the recipe re-solves once it exceeds the
    /// tolerance of one day's intake; a shortfall is the shortage check's.
    #[test]
    fn a_surplus_is_bounded_by_one_days_tolerance() {
        let (held, daily, rounding) = (2.0e12, 0.8e12, 480.0);
        // 1 g per kg NaCl of a day's 0.8 t of NaCl: 0.8 kg (8e8 ug).
        let at = |surplus_ug: f64| 1e-6 + surplus_ug / held;
        assert!(!recipe_surplus_exceeded(
            at(7.9e8),
            1e-6,
            held,
            daily,
            rounding
        ));
        assert!(recipe_surplus_exceeded(
            at(8.1e8),
            1e-6,
            held,
            daily,
            rounding
        ));
        assert!(!recipe_surplus_exceeded(
            1e-6,
            at(9e8),
            held,
            daily,
            rounding
        ));
        // Water at 3.6 kg per kg NaCl: 0.1 % of a day's water (2.88 kg).
        let water = |surplus_ug: f64| 3.6 + surplus_ug / held;
        assert!(!recipe_surplus_exceeded(
            water(2.8e9),
            3.6,
            held,
            daily,
            rounding
        ));
        assert!(recipe_surplus_exceeded(
            water(2.9e9),
            3.6,
            held,
            daily,
            rounding
        ));
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RegionalError {
    /// The factory design supports only absorber water equal to the feed water.
    #[error("unsupported absorber water: the factory design supports only 1x feed water")]
    UnsupportedAbsorberWater,
    #[error("{0}")]
    Invalid(String),
    /// No known supplier of this feed is reachable from the site: survey first.
    #[error("no known source of {0:?} at this site")]
    MissingSource(Material),
    #[error("source unavailable: {0:?}")]
    Unavailable(Material),
    /// No water source near the site gives the factory's daily water (OPS1).
    #[error("no water intake near this site gives the factory's daily water")]
    NoWaterIntake,
    /// T1: no route of the line's kind joins the two points (too steep, or
    /// water between them).
    #[error("no route for this line between the two points")]
    NoLineRoute,
    /// T1: no pipe can carry this liquid (M11 cargo id), e.g. no
    /// corrosion-resistant pipe.
    #[error("no pipe can carry {0}")]
    NoPipe(String),
    /// T1: a lot on its way uses the line; it cannot be removed now.
    #[error("a lot on its way uses this line")]
    LineInUse,
    /// T1b.1: the site stands less than the freeboard
    /// (`chemifacta_industry::SiteRules`) above the day's lake or sea level.
    #[error("the site is too close to the water")]
    SiteTooLow,
    /// T1b.1: the fresh-water intake stands less than the freeboard above
    /// the day's salt lake or sea level (salt water reaches it): it gives no
    /// fresh water.
    #[error("the water intake is too close to salt water")]
    IntakeSalted,
    /// SALT1b-2: the saltworks makes no salt (no halite) from this source's
    /// brine under these conditions (「この水源と運転条件では、塩ができません。」).
    #[error("the saltworks makes no salt from this source under these conditions")]
    NoSalt,
    /// MINE1: a mine cannot be built or changed (`MineRefusal::code`).
    #[error("mine refused: {}", .0.code())]
    Mine(MineRefusal),
    /// MET1d-1: a works cannot be built or changed (`WorksRefusal::code`).
    #[error("works refused: {}", .0.code())]
    Works(works::WorksRefusal),
    /// PET1b: a petroleum work cannot be started or changed.
    #[error("petroleum refused: {}", .0.code())]
    Petroleum(PetroleumRefusal),
    #[error(transparent)]
    Economy(#[from] EconomyError),
    #[error(transparent)]
    World(#[from] chemifacta_world::WorldError),
    #[error(transparent)]
    Environment(#[from] chemifacta_environment::Error),
    #[error(transparent)]
    Industry(#[from] chemifacta_industry::IndustryError),
    #[error(transparent)]
    Logistics(#[from] chemifacta_logistics::LogisticsError),
    #[error(transparent)]
    Process(#[from] chemifacta_process::ProcessError),
}
fn ensure(ok: bool, text: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(RegionalError::Invalid(text.into()))
    }
}
fn error(e: impl std::fmt::Display) -> RegionalError {
    RegionalError::Invalid(e.to_string())
}
fn checked(a: u128, b: u128) -> Result<u128> {
    a.checked_add(b).ok_or_else(|| error("mass overflow"))
}
fn merge(a: &mut Stock, b: &Stock) -> Result<()> {
    a.add_stock(b)?;
    Ok(())
}
fn subtract(a: &mut Stock, b: &Stock) -> Result<()> {
    let mut entries = a.entries().clone();
    for (c, m) in b.items_slice() {
        let n = entries
            .get(c)
            .copied()
            .unwrap_or_default()
            .0
            .checked_sub(m.0)
            .ok_or_else(|| error("insufficient chemical stock"))?;
        entries.insert(c.clone(), Micrograms(n));
    }
    *a = Stock::new(entries.into_iter().filter(|(_, m)| m.0 > 0))?;
    Ok(())
}
fn portion(a: &Stock, n: u128, d: u128) -> Result<Stock> {
    ensure(d > 0 && n <= d, "stock fraction")?;
    Ok(Stock::new(
        a.items_slice()
            .iter()
            .map(|(c, m)| {
                Ok((
                    c.clone(),
                    Micrograms(
                        m.0.checked_mul(n)
                            .ok_or_else(|| error("fraction overflow"))?
                            / d,
                    ),
                ))
            })
            .collect::<Result<Vec<_>>>()?,
    )?)
}
fn mass(a: &Stock) -> Result<u128> {
    Ok(a.total()?.0)
}
fn kg_stock(entries: impl IntoIterator<Item = (Chemical, f64)>) -> Result<Stock> {
    Ok(Stock::new(
        entries
            .into_iter()
            .map(|(c, kg)| {
                ensure(
                    kg.is_finite() && (0.0..1e12).contains(&kg),
                    "invalid process mass",
                )?;
                Ok((c, Micrograms((kg * 1e9).round() as u128)))
            })
            .collect::<Result<Vec<_>>>()?,
    )?)
}
fn preview_water(environment: &Environment, node: u32, liters: u64) -> Result<Stock> {
    let source = environment
        .water_node_stock(node)
        .ok_or_else(|| chemifacta_environment::Error::Invalid("missing extraction node".into()))?;
    let water = u128::from(liters) * 1_000_000_000;
    let available = source.water_mass().0;
    if water > available {
        return Err(chemifacta_environment::Error::Invalid(
            "water withdrawal exceeds stock".into(),
        )
        .into());
    }
    if water == 0 {
        return Ok(Stock::default());
    }
    // Preserve Environment::extract_water's typed overflow: procurement treats
    // it as an unavailable port, while unrelated daily production can continue.
    let entries = source
        .items_slice()
        .iter()
        .map(|(chemical, mass)| {
            Ok((
                chemical.clone(),
                Micrograms(
                    mass.0
                        .checked_mul(water)
                        .ok_or(chemifacta_environment::Error::Overflow)?
                        / available,
                ),
            ))
        })
        .collect::<chemifacta_environment::Result<Vec<_>>>()?;
    Ok(Stock::new(entries)?)
}
/// Dissolved solids of a water body: every dissolved (aqueous) species in mg
/// per kg of its water, rounded down (u64::MAX when it holds no water).
fn dissolved_mg_per_kg(stock: &Stock) -> Result<u64> {
    let water = stock.water_mass().0;
    if water == 0 {
        return Ok(u64::MAX);
    }
    let dissolved = stock
        .items_slice()
        .iter()
        .filter(|(c, _)| c.phase() == Phase::Aqueous)
        .try_fold(0u128, |sum, (_, m)| checked(sum, m.0))?;
    Ok(u64::try_from(
        dissolved
            .checked_mul(1_000_000)
            .ok_or_else(|| error("salinity overflow"))?
            / water,
    )
    .unwrap_or(u64::MAX))
}
/// Whole liters of water in a daily lot, as procurement withdraws them.
fn water_liters(stock: &Stock) -> Result<u64> {
    u64::try_from(stock.water_mass().0.div_ceil(1_000_000_000)).map_err(error)
}
/// The source terminal of a factory's water ports for an intake (OPS1): a
/// river point withdraws from the M13 node under it, a fresh lake's shore
/// from the region's lake node.
fn intake_terminal(region: &Region, option: &IntakeOption) -> Result<Terminal> {
    Ok(Terminal {
        material: Material::Water,
        node: option.node,
        origin: match option.kind {
            WaterSourceKind::River => Origin::Public,
            WaterSourceKind::Lake => Origin::Lake(
                region
                    .truth()
                    .lakes()
                    .first()
                    .ok_or_else(|| error("missing lake"))?
                    .id,
            ),
        },
    })
}
/// T1c: the water-intake rule (OPS1 design 3, T1b.1 freeboard) over the
/// M13 environment it reads river flows and lake salinity from.
#[derive(Debug, Clone, Copy)]
pub struct IntakeRule<'a> {
    pub environment: &'a Environment,
}
fn charge_value(value: f64) -> Result<u64> {
    ensure(
        value.is_finite() && value >= 0.0 && value < crate::MAX_MONEY as f64,
        "invalid cost",
    )?;
    Ok(value.ceil() as u64)
}

/// What a factory makes and how (CH1b: generalized from the two soda-ash
/// routes). Saves before CH1b hold `Sulfate` or `Ammonia` only: soda-ash
/// factories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactoryMethod {
    Sulfate,
    Ammonia,
    /// CH1b: sulfuric acid by the lead-chamber process.
    LeadChamber,
    /// SALT1b-2: salt from the lake's brine (SALT1b-1's saltworks).
    Saltworks,
}
impl FactoryMethod {
    /// The soda-ash route (None for a factory of another product).
    pub fn soda_route(self) -> Option<SodaRoute> {
        match self {
            Self::Sulfate => Some(SodaRoute::Leblanc),
            Self::Ammonia => Some(SodaRoute::Solvay),
            Self::LeadChamber | Self::Saltworks => None,
        }
    }
    pub fn product(self) -> FactoryProduct {
        match self {
            Self::Sulfate | Self::Ammonia => FactoryProduct::SodaAsh,
            Self::LeadChamber => FactoryProduct::SulfuricAcid,
            Self::Saltworks => FactoryProduct::Salt,
        }
    }
}
impl From<SodaRoute> for FactoryMethod {
    fn from(v: SodaRoute) -> Self {
        match v {
            SodaRoute::Leblanc => Self::Sulfate,
            SodaRoute::Solvay => Self::Ammonia,
        }
    }
}
/// The product a factory makes (CH1b). New products add a variant here and a
/// method above (AGENTS.md 8.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactoryProduct {
    SodaAsh,
    SulfuricAcid,
    /// SALT1b-2: salt with its composition (halite, its impurities and
    /// moisture); measured by its halite NaCl(s).
    Salt,
}
impl FactoryProduct {
    /// The market and warehouse component (a formula).
    pub fn component(self) -> &'static str {
        match self {
            Self::SodaAsh => "Na2CO3",
            Self::SulfuricAcid => "H2SO4",
            Self::Salt => "NaCl",
        }
    }
    /// The M11 cargo of the product.
    pub fn cargo(self) -> &'static str {
        match self {
            Self::SodaAsh => Material::Product.cargo(),
            Self::SulfuricAcid => Material::SulfuricAcid.cargo(),
            Self::Salt => Material::Salt.cargo(),
        }
    }
    /// The process port the product leaves by.
    pub fn port(self) -> &'static str {
        match self {
            Self::SodaAsh => "product",
            Self::SulfuricAcid => chemifacta_industry::lead_chamber::PRODUCT_PORT,
            Self::Salt => chemifacta_industry::saltworks::PRODUCT_PORT,
        }
    }
}
/// CH1b: a lead-chamber factory's design. `conditions` are the scale-free
/// operating conditions written at the CH1c-1 pilot basis (10 kg sulfur a
/// day: `chamber_volume_m3` is the chamber per 10 kg sulfur a day, so the
/// pilot records and the factory share one vocabulary); `sulfur_kg_per_day`
/// is the factory's sulfur rating (its size and design factor).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeadChamberDesign {
    pub conditions: LeadChamberPilotConditions,
    pub sulfur_kg_per_day: f64,
}
impl LeadChamberDesign {
    /// The factory's chamber volume (m3).
    pub fn chamber_volume_m3(&self) -> f64 {
        self.conditions.chamber_volume_m3 * self.sulfur_kg_per_day / PILOT_SULFUR_KG_PER_DAY
    }
    /// CH1a's process settings of the factory (the pilot's settings at the
    /// factory's sulfur rate and chamber).
    pub fn settings(&self, model: &ProcessModel) -> Result<LeadChamberSettings> {
        ensure(
            self.sulfur_kg_per_day.is_finite() && self.sulfur_kg_per_day > 0.0,
            "lead-chamber sulfur rating",
        )?;
        let mut settings = self.conditions.settings(model).map_err(error)?;
        settings.sulfur_kg_per_day = self.sulfur_kg_per_day;
        settings.chamber.volume_m3 = self.chamber_volume_m3();
        Ok(settings)
    }
}
impl MerchantPrices {
    /// CH1b: a city merchant's prices when its goods travel `freight_per_kg`
    /// from the remote market (BAL5 case B, reversed for imports): nitre =
    /// the remote price + the freight + the margin (data/industry/costs.toml).
    /// SALT1b-2 (decision 3): imported traditional sea salt = the salt price
    /// + the same freight (no margin) when no planet-resolved `salt` is given.
    pub fn with_import_freight(freight_per_kg: f64) -> Result<Self> {
        ensure(
            freight_per_kg.is_finite() && freight_per_kg >= 0.0,
            "import freight",
        )?;
        let costs = bundled_costs()?;
        Ok(Self {
            nitre_per_kg: costs.nitre_remote_per_kg + freight_per_kg + costs.import_margin_per_kg,
            imported_salt_per_kg: costs.salt_per_kg + freight_per_kg,
            salt: None,
            sulfuric_acid_per_kg: costs.sulfuric_acid_per_kg,
            sulfuric_acid_freight_per_kg: 0.0,
            market: None,
        })
    }
    /// SALT1b-4 (rules 1-3): `with_import_freight` together with the city
    /// merchant's traditional salt resolved over the planet's regions.
    pub fn with_salt(freight_per_kg: f64, salt: MerchantSalt) -> Result<Self> {
        let mut prices = Self::with_import_freight(freight_per_kg)?;
        prices.imported_salt_per_kg = salt.silver_per_kg;
        prices.salt = Some(salt);
        Ok(prices)
    }
    /// BAL7b (F2): set the city merchant's delivered sulfuric acid price
    /// resolved from the planet's sulfur/pyrite-bearing regions.
    pub fn with_sulfuric_acid(mut self, silver_per_kg: f64) -> Result<Self> {
        ensure(
            silver_per_kg.is_finite() && silver_per_kg >= 0.0,
            "merchant sulfuric acid price",
        )?;
        self.sulfuric_acid_per_kg = silver_per_kg;
        Ok(self)
    }
}
/// SALT1b-2: a saltworks' design. `conditions` are the player's scale-free
/// operating conditions; the rest is fixed when the works is built: its
/// feed rating, its site's climate and the installation it bought.
/// `brine` is the composition the daily recipe is solved for (the brine of
/// 1,000 kg of its water): the source's when built, the held brine's after
/// a change (`refresh_saltworks_batches`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaltworksDesign {
    pub conditions: chemifacta_industry::saltworks::SaltworksConditions,
    pub feed_water_kg_per_day: f64,
    pub annual_evaporation_mm: f64,
    pub annual_precipitation_mm: f64,
    pub ambient_temperature_k: f64,
    pub brine: Stock,
    pub installation: chemifacta_industry::saltworks::SaltworksInstallation,
}
impl SaltworksDesign {
    pub fn climate(&self) -> chemifacta_process::salt::SaltworksClimate {
        chemifacta_process::salt::SaltworksClimate {
            annual_evaporation_mm: self.annual_evaporation_mm,
            annual_precipitation_mm: self.annual_precipitation_mm,
            ambient_temperature_k: chemifacta_core::units::Temperature(self.ambient_temperature_k),
        }
    }
    /// The ponds' floor upkeep, whole silver a year (rounded down).
    pub fn floor_upkeep_per_year(&self) -> Result<u64> {
        let silver = chemifacta_industry::saltworks::SaltworksCapital::bundled()?
            .pond_upkeep_per_year(self.installation.pond_area_m2);
        ensure(
            silver.is_finite() && (0.0..1e15).contains(&silver),
            "pond upkeep",
        )?;
        Ok(silver as u64)
    }
}
/// What to quote or build (CH1b).
#[derive(Debug, Clone, PartialEq)]
pub enum FactoryDesign {
    Soda {
        route: SodaRoute,
        settings: Box<SodaSettings>,
    },
    /// The lead chamber at these pilot-basis conditions; the sulfur rating
    /// follows the size and design factor (`CapacitySettings::lead_chamber`).
    LeadChamber(LeadChamberPilotConditions),
    /// SALT1b-2: a saltworks on the region's lake brine at these conditions;
    /// the feed rating follows the size and design factor
    /// (`data/industry/saltworks.toml`).
    Saltworks(chemifacta_industry::saltworks::SaltworksConditions),
}
impl FactoryDesign {
    pub fn method(&self) -> FactoryMethod {
        match self {
            Self::Soda { route, .. } => (*route).into(),
            Self::LeadChamber(_) => FactoryMethod::LeadChamber,
            Self::Saltworks(_) => FactoryMethod::Saltworks,
        }
    }
}
/// CH1b: prices a factory pays a city merchant that depend on the region
/// (imports: the remote price + the freight + the margin). Fixed in the
/// factory's feed when it is built.
#[derive(Debug, Clone, PartialEq)]
pub struct MerchantPrices {
    pub nitre_per_kg: f64,
    /// SALT1b-2: the price of imported traditional sea salt in a region whose
    /// lake gives no traditional salt (decision 3), or the resolved merchant
    /// salt price when `salt` is `Some`.
    pub imported_salt_per_kg: f64,
    /// SALT1b-4: the city merchant's traditional salt resolved over the
    /// planet's regions at world generation (rules 1-3).
    pub salt: Option<MerchantSalt>,
    /// BAL7b (F2): delivered sulfuric acid price per kg H2SO4 at this
    /// region's city merchant (cheapest delivery from a region with sulfur
    /// or pyrite).
    pub sulfuric_acid_per_kg: f64,
    /// ECON2b-1: the freight part of that price, which the merchant chemical
    /// markets add to both of their acid prices.
    pub sulfuric_acid_freight_per_kg: f64,
    /// ECON2b-1: the city's merchant chemical market as a new works would
    /// meet it (None before the markets: the prices above).
    pub market: Option<MerchantBook>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactoryStatus {
    Running,
    Waiting,
    Stopped,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feed {
    pub port: String,
    pub material: Material,
    pub source: Terminal,
    pub daily_stock: Stock,
    pub route: RouteQuote,
    pub stock: Stock,
    /// CH1b: the price per kg this feed pays its source when it differs from
    /// the uniform `Costs` (a city merchant's imported nitre: the region's
    /// import price, fixed when the factory was built). Absent before CH1b.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silver_per_kg: Option<f64>,
    /// SALT1b-2: a salt feed's lot from the city merchant (decision 2): the
    /// merchant's traditional salt holding the port's daily halite, fixed
    /// when the factory was built (or when an older save was loaded). The
    /// lot is an external input to the region. Absent for other feeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merchant_lot: Option<Stock>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Factory {
    pub id: u64,
    pub site: NodeId,
    pub position: Position,
    pub method: FactoryMethod,
    pub start_day: u64,
    pub status: FactoryStatus,
    pub waiting_days: u64,
    /// The product a day: Na2CO3, or H2SO4 (100 %) in the product acid.
    pub product_kg_per_day: f64,
    pub size: FactorySize,
    pub capacity_factor: f64,
    pub capacity: CapacityEvaluation,
    pub crew_per_shift: u64,
    pub shifts_per_day: u64,
    pub crew_count: u64,
    pub operating_silver_per_day: u64,
    pub feeds: Vec<Feed>,
    pub outputs: BTreeMap<String, Stock>,
    pub byproducts: Stock,
    /// MET1b-2: a pyrite-fired lead chamber keeps its pyrites cinder in the
    /// regional depot for ironmaking instead of disposing of it with the
    /// nitre cake (MET1a decision 1). Omitted when false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keep_cinder: bool,
    /// HP1e-2: a lead chamber takes its nitrogen oxides from ammonia burnt
    /// on a gauze (「アンモニアの酸化ガス」) instead of its nitre pot.
    /// Omitted when false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ammonia_nox: bool,
    /// MET2b-3: a sulfur-fed lead chamber takes its sulfur from the SO2 gas of a
    /// copper smelter on its cell (the sulfur the gas holds goes to its feed);
    /// it buys none. Omitted when false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub gas_fed: bool,
    pub produced_days: u64,
    pub enabled: bool,
    settings: [f64; 11],
    /// PROC5 raw composition and physical settings; absent on older saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brine_purification: Option<chemifacta_process::brine_purification::BrinePurificationDesign>,
    /// PROC5b.1 installed design and fixed upkeep basis (booked for new builds,
    /// estimated on migration). Required geometry may follow a changed feed;
    /// this installation record stays fixed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purification_installation: Option<PurificationInstallation>,
    /// None retains the frozen BAL2/SX1 process for old fixtures and saves.
    /// New gameplay supplies explicit conditions through SodaSettings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammonia_recovery_conditions: Option<RecoveryConditions>,
    equipment_count: u64,
    /// OPS1: after the player resumes a paused factory, the first day its
    /// reassembled crew may produce. Cleared once that day is reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew_ready_day: Option<u64>,
    /// CH1b: the design of a lead-chamber factory (`method` LeadChamber);
    /// absent for soda-ash factories, so their saves keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_chamber: Option<LeadChamberDesign>,
    /// ECON2b-1: the latest day's purchases from the merchant chemical
    /// markets; absent before the markets (older saves keep their bytes).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub merchant_last: BTreeMap<MerchantChemical, MerchantRecord>,
    /// HP1d: the makeup ammonia's sources on its latest day, kept from the
    /// first day the warehouse gave any (older saves keep their bytes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammonia_makeup: Option<works::AmmoniaMakeup>,
    /// SALT1b-2: the design of a saltworks (`method` Saltworks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saltworks: Option<SaltworksDesign>,
    /// SALT1b-3: a sulfate works' salt as it is delivered (impurities and
    /// water per kg NaCl); absent in earlier saves (adopted on loading).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salt_feed: Option<chemifacta_process::soda::SaltFeedDesign>,
    /// ACID2d-2: attachable packed-stone HCl absorption tower on a Leblanc
    /// (`Sulfate`) factory; omitted on older or un-equipped factories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hcl_absorber: Option<HclAbsorberState>,
    /// ACID2e: accident damage halting operation until repaired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damaged: Option<works::DamageLevel>,
    // Derived from immutable process inputs; never a physical/saved inventory.
    #[serde(skip)]
    process_cache: ProcessCache,
}
/// ACID2d-2: Leblanc factory HCl packed absorption tower state & last-day run telemetry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HclAbsorberState {
    pub construction_silver: u64,
    /// Player-configured wash water per kg daily NaCl feed (`0..=5`, default `1.43`).
    pub water_per_kg_nacl: f64,
    #[serde(default)]
    pub last_recovered_kg_per_day: f64,
    #[serde(default)]
    pub last_hcl_mass_fraction: f64,
    #[serde(default)]
    pub last_emitted_hcl_kg_per_day: f64,
    #[serde(default)]
    pub last_recovery_fraction: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PurificationInstallation {
    pub equipment: chemifacta_industry::capital::PurificationEquipment,
    /// PROC5b.1 A1: the directly fired / live-steam units as bought. Like the
    /// purification equipment, they stay fixed when the feed composition
    /// later changes the required sizes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub direct_heat_equipment: Vec<chemifacta_industry::capital::DirectHeatEquipment>,
    /// Total factory construction (not just its purification equipment).
    pub construction_silver: u64,
}
impl PurificationInstallation {
    /// The installation a quote buys (None for a train without purification).
    pub(crate) fn bought(capacity: &CapacityEvaluation, construction_silver: u64) -> Option<Self> {
        capacity
            .purification_equipment
            .clone()
            .map(|equipment| Self {
                equipment,
                direct_heat_equipment: capacity.direct_heat_equipment.clone().unwrap_or_default(),
                construction_silver,
            })
    }
}
// Cache equality deliberately ignores derived state (including cold loads).
#[derive(Debug, Clone, Default)]
struct ProcessCache(Option<std::sync::Arc<CachedProcess>>);
impl PartialEq for ProcessCache {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}
#[derive(Debug)]
struct CachedProcess {
    method: FactoryMethod,
    size: FactorySize,
    capacity_factor: u64,
    product_kg_per_day: u64,
    settings: [u64; 11],
    brine_purification: Option<chemifacta_process::brine_purification::BrinePurificationDesign>,
    ammonia_recovery_conditions: Option<RecoveryConditions>,
    lead_chamber: Option<LeadChamberDesign>,
    ammonia_nox: bool,
    saltworks: Option<SaltworksDesign>,
    salt_feed: Option<chemifacta_process::soda::SaltFeedDesign>,
    heat_gj_per_day: f64,
    expected_mass_residual_ug: f64,
    boundary_quantization_bound_ug: f64,
    incoming: Stock,
    external_inputs: Stock,
    /// The construction cost the quote booked (same inputs, same rounding),
    /// the base of the OPS1 upkeep.
    construction_silver: u64,
}
/// A design solved at the factory boundary (CH1b: soda routes or the lead
/// chamber), per tonne of product.
#[derive(Debug, Clone)]
pub(crate) struct SolvedDesign {
    pub(crate) method: FactoryMethod,
    pub(crate) loads: Vec<LocationLoad>,
    pub(crate) demands: Vec<chemifacta_industry::Demand>,
    pub(crate) mass_residual_kg_s: f64,
    pub(crate) product_kg_s: f64,
    pub(crate) external_heating_gj_per_t: f64,
    pub(crate) sulfur_source: Option<chemifacta_core::sulfuric_acid::SulfurSource>,
    pub(crate) soda: Option<ProcessPlan>,
    pub(crate) lead_chamber: Option<chemifacta_industry::lead_chamber::LeadChamberPlan>,
    pub(crate) saltworks: Option<std::sync::Arc<chemifacta_industry::saltworks::SaltworksPlan>>,
}
impl SolvedDesign {
    fn soda(route: SodaRoute, settings: SodaSettings) -> Result<Self> {
        let plan = ProcessPlan::solve(process_model()?, route, settings)?;
        Ok(Self {
            method: route.into(),
            loads: plan.metrics.location_loads.clone(),
            demands: plan.demands.clone(),
            mass_residual_kg_s: plan.balance.mass_residual_kg_s,
            product_kg_s: plan.metrics.product_kg_s,
            external_heating_gj_per_t: plan.metrics.external_heating_gj_per_t,
            sulfur_source: None,
            soda: Some(plan),
            lead_chamber: None,
            saltworks: None,
        })
    }
    fn lead_chamber(design: &LeadChamberDesign) -> Result<Self> {
        let model = lead_chamber_model()?;
        let plan = chemifacta_industry::lead_chamber::LeadChamberPlan::solve(
            model,
            design.settings(model)?,
        )?;
        Ok(Self {
            method: FactoryMethod::LeadChamber,
            loads: plan.loads.clone(),
            demands: plan.demands.clone(),
            mass_residual_kg_s: plan.balance.mass_residual_kg_s,
            product_kg_s: plan.product_kg_s(),
            external_heating_gj_per_t: plan.external_heating_gj_per_t(),
            sulfur_source: Some(design.conditions.source),
            soda: None,
            lead_chamber: Some(plan),
            saltworks: None,
        })
    }
    /// HP1e-2: the lead chamber with an ammonia burner in place of its
    /// nitre pot (`chamber_nox`).
    fn with_ammonia_nox(mut self) -> Result<Self> {
        let model = lead_chamber_model()?;
        self.loads = chamber_nox::ammonia_nox_loads(model, &self.loads)?;
        let mut grouped: BTreeMap<Material, chemifacta_industry::Demand> = BTreeMap::new();
        for load in &self.loads {
            if !load.transport_required || load.mass_kg_per_t_product == 0.0 {
                continue;
            }
            let material = self.classify(load)?;
            let demand = grouped
                .entry(material)
                .or_insert(chemifacta_industry::Demand {
                    material,
                    mass_kg_per_t: 0.0,
                    boundary_ports: Vec::new(),
                });
            demand.mass_kg_per_t += load.mass_kg_per_t_product;
            demand.boundary_ports.push(load.port.clone());
        }
        self.demands = grouped.into_values().collect();
        Ok(self)
    }
    /// SALT1b-2: a saltworks of `size` (its scale) at its design.
    fn saltworks(design: &SaltworksDesign, size: FactorySize) -> Result<Self> {
        Self::saltworks_from(salt::saltworks_plan(design, size)?)
    }
    fn saltworks_from(
        plan: std::sync::Arc<chemifacta_industry::saltworks::SaltworksPlan>,
    ) -> Result<Self> {
        Ok(Self {
            method: FactoryMethod::Saltworks,
            loads: plan.loads.clone(),
            demands: plan.demands.clone(),
            mass_residual_kg_s: plan.mass_residual_kg_s,
            product_kg_s: plan.product_kg_s(),
            external_heating_gj_per_t: 0.0,
            sulfur_source: None,
            soda: None,
            lead_chamber: None,
            saltworks: Some(plan),
        })
    }
    fn classify(&self, load: &LocationLoad) -> Result<Material> {
        if self.method == FactoryMethod::Saltworks {
            return Ok(chemifacta_industry::saltworks::classify(load)?);
        }
        Ok(match (self.sulfur_source, self.method.soda_route()) {
            (Some(source), _) => chemifacta_industry::lead_chamber::classify(source, load)?,
            (None, Some(route)) => classify(route, load)?,
            (None, None) => return Err(error("factory design without a process")),
        })
    }
}
impl Factory {
    pub fn soda_settings(&self) -> SodaSettings {
        SodaSettings {
            brine_purification: self.brine_purification.clone(),
            salt_feed: self.salt_feed.clone(),
            ammonia_recovery_conditions: self.ammonia_recovery_conditions,
            ..settings(self.settings)
        }
    }
    /// What the factory makes (CH1b).
    pub fn product(&self) -> FactoryProduct {
        self.method.product()
    }
    /// PH1d: kg of product of the last day (0 while it does not work): a
    /// saltworks' salt as it is stored, else the design output.
    pub fn last_output_kg(&self) -> Result<f64> {
        if !self.enabled || self.status != FactoryStatus::Running || self.produced_days == 0 {
            return Ok(0.0);
        }
        if self.product() != FactoryProduct::Salt {
            return Ok(self.product_kg_per_day);
        }
        Ok(
            match self
                .outputs
                .get(chemifacta_industry::saltworks::PRODUCT_PORT)
            {
                Some(stock) => mass(stock)? as f64 / 1e9,
                None => 0.0,
            },
        )
    }
    /// The design a quote of this factory would take.
    pub fn design(&self) -> Result<FactoryDesign> {
        Ok(
            match (
                self.method.soda_route(),
                &self.lead_chamber,
                &self.saltworks,
            ) {
                (Some(route), None, None) => FactoryDesign::Soda {
                    route,
                    settings: Box::new(self.soda_settings()),
                },
                (None, Some(d), None) => FactoryDesign::LeadChamber(d.conditions),
                (None, None, Some(d)) if self.method == FactoryMethod::Saltworks => {
                    FactoryDesign::Saltworks(d.conditions)
                }
                _ => return Err(error("factory method and design disagree")),
            },
        )
    }
    fn solved(&self) -> Result<SolvedDesign> {
        match (
            self.method.soda_route(),
            &self.lead_chamber,
            &self.saltworks,
        ) {
            (Some(route), None, None) => SolvedDesign::soda(route, self.soda_settings()),
            (None, Some(design), None) => {
                let plan = SolvedDesign::lead_chamber(design)?;
                if self.ammonia_nox {
                    plan.with_ammonia_nox()
                } else {
                    Ok(plan)
                }
            }
            (None, None, Some(design)) if self.method == FactoryMethod::Saltworks => {
                SolvedDesign::saltworks(design, self.size)
            }
            _ => Err(error("factory method and design disagree")),
        }
    }
    fn process(&mut self) -> Result<std::sync::Arc<CachedProcess>> {
        capacity::validate_capacity_factor(self.capacity_factor)?;
        validate_recovery_hardware(self.ammonia_recovery_conditions.as_ref())?;
        let key = self.settings.map(f64::to_bits);
        if let Some(cache) = &self.process_cache.0
            && cache.method == self.method
            && cache.size == self.size
            && cache.capacity_factor == self.capacity_factor.to_bits()
            && cache.product_kg_per_day == self.product_kg_per_day.to_bits()
            && cache.settings == key
            && cache.brine_purification == self.brine_purification
            && cache.ammonia_recovery_conditions == self.ammonia_recovery_conditions
            && cache.lead_chamber == self.lead_chamber
            && cache.ammonia_nox == self.ammonia_nox
            && cache.saltworks == self.saltworks
            && cache.salt_feed == self.salt_feed
        {
            return Ok(cache.clone());
        }
        let plan = self.solved()?;
        // The validated steady-state residual is a rate. Scale by the actual
        // equivalent processing time; a fixed microgram/day ceiling would be
        // an implicit small-plant limit. Audit integer rounding separately.
        let expected_mass_residual_ug =
            -plan.mass_residual_kg_s * (self.product_kg_per_day / plan.product_kg_s) * 1e9;
        let boundary_terms = plan
            .loads
            .iter()
            .map(|load| load.species_kg_per_t_product.len())
            .sum::<usize>() as f64;
        let boundary_ug = plan
            .loads
            .iter()
            .flat_map(|load| load.species_kg_per_t_product.values())
            .map(|kg| kg * self.product_kg_per_day / 1000.0 * 1e9)
            .sum::<f64>();
        // Half a microgram for every independently rounded boundary species.
        // gamma(n) bounds floating point accumulation/normalization roundoff;
        // eight operations per term conservatively cover molar-mass conversion,
        // summation, per-ton normalization and conversion to a daily lot.
        let roundoff = 8.0 * boundary_terms * f64::EPSILON;
        let boundary_quantization_bound_ug =
            boundary_terms * 0.5 + roundoff / (1.0 - roundoff) * boundary_ug;
        ensure(
            expected_mass_residual_ug.is_finite()
                && boundary_quantization_bound_ug.is_finite()
                && boundary_quantization_bound_ug >= 0.0,
            "invalid process residual bound",
        )?;
        let construction_silver = self.construction_silver()?;
        let mut incoming = Stock::default();
        let mut external_inputs = Stock::default();
        for load in &plan.loads {
            if load.incoming {
                let stock = load_stock(load, self.product_kg_per_day)?;
                merge(&mut incoming, &stock)?;
                if !load.transport_required {
                    merge(&mut external_inputs, &stock)?;
                }
            }
        }
        let cache = std::sync::Arc::new(CachedProcess {
            method: self.method,
            size: self.size,
            capacity_factor: self.capacity_factor.to_bits(),
            product_kg_per_day: self.product_kg_per_day.to_bits(),
            settings: key,
            brine_purification: self.brine_purification.clone(),
            ammonia_recovery_conditions: self.ammonia_recovery_conditions,
            lead_chamber: self.lead_chamber,
            ammonia_nox: self.ammonia_nox,
            saltworks: self.saltworks.clone(),
            salt_feed: self.salt_feed.clone(),
            heat_gj_per_day: plan.external_heating_gj_per_t * self.product_kg_per_day / 1000.0,
            expected_mass_residual_ug,
            boundary_quantization_bound_ug,
            incoming,
            external_inputs,
            construction_silver,
        });
        self.process_cache.0 = Some(cache.clone());
        Ok(cache)
    }
    /// Fixed installation cost (OPS1 upkeep base). Legacy plans without
    /// sized purification retain their historical deterministic calculation.
    pub fn construction_silver(&self) -> Result<u64> {
        let extra = self
            .hcl_absorber
            .as_ref()
            .map_or(0, |a| a.construction_silver);
        if let Some(installation) = &self.purification_installation {
            return Ok(installation.construction_silver.saturating_add(extra));
        }
        // SALT1b-2: the installation as bought.
        if let Some(design) = &self.saltworks {
            return Ok(design
                .installation
                .construction_silver
                .saturating_add(extra));
        }
        let base = match (self.method.soda_route(), &self.lead_chamber) {
            (Some(route), None) => construction_silver(
                process_model()?,
                route,
                &self.soda_settings(),
                self.size,
                self.capacity_factor,
                self.capacity.purification_equipment.as_ref(),
                self.capacity
                    .direct_heat_equipment
                    .as_deref()
                    .unwrap_or_default(),
            )?,
            (None, Some(design)) => lead_chamber_construction_silver(design)?,
            _ => return Err(error("factory method and design disagree")),
        };
        Ok(base.saturating_add(extra))
    }
    /// OPS1 daily upkeep (whole silver, rounded down), paid in every state.
    pub fn upkeep_silver_per_day(&self) -> Result<u64> {
        let operation = OperationSettings::bundled()?;
        // SALT1b-2: a saltworks also keeps its ponds' floor.
        if let Some(design) = &self.saltworks {
            return Ok(operation.saltworks_upkeep_per_day(
                design.installation.construction_silver,
                design.floor_upkeep_per_year()?,
            ));
        }
        Ok(operation.factory_upkeep_per_day(self.method, self.construction_silver()?))
    }
    /// The player paused the factory (its crew is disbanded).
    pub fn paused(&self) -> bool {
        !self.enabled
    }
    /// Day its reassembled crew may first produce after a resume (OPS1).
    pub fn reassembly_until(&self) -> Option<u64> {
        self.crew_ready_day.filter(|_| self.enabled)
    }
}
/// CH1b: construction cost of a lead-chamber factory, rounded up to whole
/// silver (Sorel's La Roseraie items, `LeadChamberCapital`).
fn lead_chamber_construction_silver(design: &LeadChamberDesign) -> Result<u64> {
    let settings = design.settings(lead_chamber_model()?)?;
    charge_value(chemifacta_industry::lead_chamber::LeadChamberCapital::bundled()?.cost(&settings)?)
}
/// CH1b: the units of a lead-chamber works (the CH1a flowsheet's nodes).
fn lead_chamber_equipment_count(design: &LeadChamberDesign) -> Result<u64> {
    let model = lead_chamber_model()?;
    Ok(design.settings(model)?.flowsheet(model)?.nodes.len() as u64)
}
/// Construction cost of a train: the estimate of `quote_build_scaled`,
/// rounded up to whole silver.
fn construction_silver(
    model: &ProcessModel,
    route: SodaRoute,
    settings: &SodaSettings,
    size: FactorySize,
    design_factor: f64,
    purification_equipment: Option<&chemifacta_industry::capital::PurificationEquipment>,
    direct_heat: &[chemifacta_industry::capital::DirectHeatEquipment],
) -> Result<u64> {
    let dimensions = size.dimensions_scaled(design_factor)?;
    let graph = settings.flowsheet(model, route)?;
    // The standard train uses PILOT cylinders; sized trains apply the
    // existing M7 cylinder preset to the same computational flowsheet.
    charge_value(
        chemifacta_industry::capital::construction_cost_with_purification(
            graph.nodes.len() as u64,
            route,
            settings,
            dimensions,
            model,
            purification_equipment,
            direct_heat,
        )?,
    )
}
#[derive(Debug, Clone, PartialEq)]
pub struct FactoryQuote {
    pub candidate: NodeId,
    pub position: Position,
    pub method: FactoryMethod,
    pub construction_silver: u64,
    pub product_kg_per_day: f64,
    pub size: FactorySize,
    pub capacity_factor: f64,
    pub capacity: CapacityEvaluation,
    pub crew_per_shift: u64,
    pub shifts_per_day: u64,
    pub crew_count: u64,
    pub equipment_count: u64,
    pub feeds: Vec<Feed>,
    pub outputs: BTreeMap<String, Stock>,
    pub operating_silver_per_day: u64,
    pub settings: SodaSettings,
    /// OPS1: water intake choices of the site, nearest first (empty when the
    /// process takes no water), and the chosen one.
    pub intakes: Vec<IntakeOption>,
    pub intake: Option<usize>,
    /// Daily water withdrawal of every water port (whole liters per port).
    pub water_liters_per_day: u64,
    /// OPS1 daily upkeep of this construction cost.
    pub upkeep_silver_per_day: u64,
    /// CH1b: the lead-chamber design (None for a soda-ash factory, whose
    /// design is `settings`).
    pub lead_chamber: Option<LeadChamberDesign>,
    /// CH1b: where the factory's sulfuric acid would come from today (None
    /// when it uses no acid).
    pub acid_supply: Option<AcidSupply>,
    /// SALT1b-2: the saltworks design (None for other factories).
    pub saltworks: Option<SaltworksDesign>,
}
/// LOC2: Public summary of a candidate quote when raw brine has been surveyed
/// (`BulkSalt` + `NaCl` ppm) without a 4-salt sample analysis (`NaCl`, `MgCl2`,
/// `CaCl2`, `Na2SO4`). Capacity, construction cost, and intake comparisons are
/// withheld while source feasibility checks and construction remain available.
#[derive(Debug, Clone, PartialEq)]
pub struct UnanalysedBrineQuote {
    pub candidate: NodeId,
    pub position: Position,
    pub method: FactoryMethod,
    pub size: FactorySize,
    pub capacity_factor: f64,
    pub feeds: Vec<Feed>,
    pub acid_supply: Option<AcidSupply>,
}
/// LOC2: Construction quote bound to player knowledge.
#[derive(Debug, Clone, PartialEq)]
pub enum KnownFactoryQuote {
    Estimated {
        quote: Box<FactoryQuote>,
        brine_analysis_day: Option<u64>,
    },
    UnanalysedBrine(UnanalysedBrineQuote),
}
/// CH1b: where a factory's sulfuric acid comes from. Own acid first: the
/// warehouses of the region's lead-chamber factories (lowest id first), then
/// acid received from other regions (the depot), then the city merchant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcidSupply {
    /// 「硫酸：倉庫の硫酸を使います」
    Warehouse { factory: u64 },
    /// Acid shipped in from another region.
    Depot,
    /// 「硫酸：{都市名} の商人から買います（{単価} 銀/kg）」
    Merchant,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RegionalDayReport {
    pub day: u64,
    pub produced: Vec<u64>,
    pub arrived_shipments: Vec<u64>,
    pub environment: chemifacta_environment::DayReport,
    pub economy: crate::DayReport,
    /// What each factory did today and why it did not produce (BAL3).
    pub factories: BTreeMap<u64, FactoryDay>,
    /// T1: freight that entered each link today. Report only.
    pub link_flows: BTreeMap<chemifacta_logistics::LinkId, chemifacta_logistics::LinkFlow>,
    /// ACID2e: accidents recorded today in this region.
    pub incidents: Vec<works::IncidentRecord>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialAudit {
    pub balanced: bool,
    pub initial: Micrograms,
    pub external_inputs: Micrograms,
    pub present: Micrograms,
    pub exported: Micrograms,
    /// Signed validated solver residual plus boundary integer quantization.
    pub process_rounding_ug: i128,
    /// W1 planet boundaries of this region (included in the totals above):
    /// lots sent to / received from other regions, ocean-boundary seawater.
    pub interregion_out: Micrograms,
    pub interregion_in: Micrograms,
    pub ocean_inputs: Micrograms,
    pub world_balanced: bool,
    pub environment_balanced: bool,
    pub logistics_balanced: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transit {
    factory: u64,
    port: String,
    stock: Stock,
}
/// RES3a: the solutes of a water sample, micrograms: the neutral salts of
/// the water analyses by formula, and every other solute together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterSolutes {
    pub salts_ug: BTreeMap<String, u128>,
    pub other_ug: u128,
}

/// Region and Economy are borrowed so the existing world survey owner stays
/// canonical. Save these three objects as one transaction in the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionalIndustry {
    seed: u64,
    day: u64,
    #[serde(with = "environment_save")]
    environment: Environment,
    #[serde(with = "logistics_save")]
    logistics: LogisticsState,
    factories: BTreeMap<u64, Factory>,
    warehouse: BTreeMap<u64, Stock>,
    transit: BTreeMap<u64, Transit>,
    next_id: u64,
    initial_mass: Micrograms,
    external_inputs: Stock,
    product_exports: Stock,
    /// ECON5: raw goods of the warehouse sold to the city's merchant; they
    /// have left the region. Omitted when nothing was sold.
    #[serde(default, skip_serializing_if = "is_empty_stock")]
    raw_sold: Stock,
    internal_water: Stock,
    industrial_ore: MassInventory,
    process_rounding_ug: i128,
    /// W1 regional depot: goods received from other planet regions, by M11
    /// cargo id. Omitted when empty, so pre-W1 saves keep their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    depot: BTreeMap<String, Stock>,
    /// W1 planet boundary ledgers of this region: lots that left for / arrived
    /// from other regions, and seawater entering through the ocean boundary.
    #[serde(default, skip_serializing_if = "is_empty_stock")]
    interregion_out: Stock,
    #[serde(default, skip_serializing_if = "is_empty_stock")]
    interregion_in: Stock,
    #[serde(default, skip_serializing_if = "is_empty_stock")]
    ocean_inputs: Stock,
    /// T1: lines the player built. Omitted until the first line, so saves
    /// from before T1 (read as having no lines) keep their bytes.
    #[serde(default, skip_serializing_if = "transport::Lines::is_initial")]
    lines: transport::Lines,
    /// MINE1: mines the player built, by id (above `MINE_ID_BASE`). Omitted
    /// when there is none, so saves from before MINE1 keep their bytes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    mines: BTreeMap<u64, Mine>,
    /// MINE1: mine lots on their way to the warehouse, by shipment id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    mine_transit: BTreeMap<u64, MineTransit>,
    /// MET1b-2: whole-ore lots kept at mines, by mine id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    mine_yards: BTreeMap<u64, mine::MineYard>,
    /// MET1b-2: yard ore and cinder issued as composition-preserving lots
    /// (left the regional account).
    #[serde(default, skip_serializing_if = "is_empty_stock")]
    lots_issued: Stock,
    /// MET1c: whole-ore lots moved from a mine's yard to the regional
    /// warehouse (「置き場から払い出す」), by mine id; the same mine's lots
    /// are mixed into one. Omitted when there is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    depot_lots: BTreeMap<u64, mine::MineYard>,
    /// MET1d (decision Q1 A): the seam lots of a deposit of several coal
    /// seams, at the mine's yard and in the warehouse, by mine id and seam.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    mine_seam_yards: BTreeMap<u64, BTreeMap<String, mine::MineYard>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    depot_seam_lots: BTreeMap<u64, BTreeMap<String, mine::MineYard>>,
    /// MET1d-1: logging camps, charcoal kilns and coke ovens, by id (above
    /// `works::WORKS_ID_BASE`); their items in the warehouse, the lots they
    /// released, the releases waiting for the next day, their element
    /// account and their emissions into the environment (a boundary input
    /// of the regional mass account). All omitted when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    works: BTreeMap<u64, works::Works>,
    /// ECON3c.1: the merchants' prices the works of this region use, copied
    /// when the first works is built here. Omitted until then; a region that
    /// has works without it (a save from before) runs on the earlier prices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    input_prices: Option<works::WorksInputPrices>,
    /// ECON4c: what the city's merchants have brought this year of the wares
    /// they bring only so much of. Omitted until such a ware is bought.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    merchant_year: Option<works::MerchantYear>,
    /// ECON4d: the city's basic chemicals' prices of the day against the base
    /// era's, set at the start of each day of a game with the new methods. Omitted
    /// without them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    basic_index: Option<crate::BasicIndex>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    works_store: BTreeMap<String, chemifacta_core::metallurgy::lot::Lot>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    works_released: BTreeMap<String, works::ReleasedLot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    works_pending: Vec<works::PendingRelease>,
    #[serde(default, skip_serializing_if = "works::WorksAccount::is_empty")]
    works_account: works::WorksAccount,
    #[serde(default, skip_serializing_if = "is_empty_stock")]
    works_emitted: Stock,
    /// ENV2: the radon of the nuclear works' stacks and of the lots lying on the
    /// land goes to the region's air. Set when the first nuclear works of a game
    /// is built while nothing nuclear exists (an older save with nuclear lots
    /// keeps its radon in them). Omitted when false.
    #[serde(default, skip_serializing_if = "is_false")]
    radon_to_air: bool,
    /// ENV2: today's radon sources, handed to the environment with the day.
    #[serde(skip)]
    radon_today: Vec<chemifacta_environment::RadonEmission>,
    /// FOR1: the logging camps that moved today (a report, never saved).
    #[serde(skip)]
    camp_moves_today: Vec<works::CampMove>,
    /// MET1d-3 (decision 1, Q1 B): where the works' items lie, kg by place;
    /// an item without an entry lies at the warehouse's point (the city:
    /// saves from before MET1d-3). Omitted when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    works_places: BTreeMap<String, Vec<haul::HeldAt>>,
    /// MET1d-3 (decision 2): ore, limestone and coal lots received from
    /// other regions (at the city), by key; the same key's lots are mixed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    received_lots: BTreeMap<String, mine::MineYard>,
    /// MET1d-3 (Q2 b): the analysed samples of the woods and coals the kilns
    /// and ovens of this region have carbonized (the location comparison's
    /// fuels). Omitted when empty.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    carbonized: std::collections::BTreeSet<String>,
    /// CER1d: the grades of the warehouse's glass (code
    /// `colour/stones/bubbles` → kg; their sum is the glass item's mass).
    /// Omitted when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    glass_grades: BTreeMap<String, f64>,
    /// GEO1d-5: the grades of the warehouse's porcelain (code of the water
    /// absorption class or `bloated` → kg; their sum is the item's mass).
    /// Omitted when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    porcelain_grades: BTreeMap<String, f64>,
    /// ACID2d-2: volatile free NH3 (mol) captured into `works_store[LIQUOR]`
    /// by coke-oven gas scrubbers (remaining NH3 is fixed NH4+ needing lime).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    liquor_free_nh3_mol: f64,
    /// HP1e-2: the standing order of soda nitre into the warehouse
    /// (「硝石（都市の商人から買う）」). Omitted when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nitre_order: Option<works::NitreOrder>,
    /// ACID2e: standing city-merchant orders for commercial explosives.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    explosive_orders: BTreeMap<works::ExplosiveKind, works::ExplosiveOrder>,
    /// ACID2e: recorded safety incidents (powder magazines, refineries, blasting).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    incidents: Vec<works::IncidentRecord>,
    /// PET1b: boreholes, oil wells and pits on organic beds, and what they
    /// hold. Omitted until the first rig or pit.
    #[serde(default, skip_serializing_if = "PetroleumWorks::is_unused")]
    petroleum: PetroleumWorks,
    /// T1 display: freight on each link on the last advanced day. Never
    /// saved, never read by the simulation, ignored by equality.
    #[serde(skip)]
    day_flows: transport::DayFlows,
    /// T1b: today's public map, rebuilt when its inputs change. Never saved,
    /// ignored by equality (derived from the region, knowledge, catalogue).
    #[serde(skip)]
    public_cache: transport::PublicCache,
}
fn is_false(flag: &bool) -> bool {
    !*flag
}
fn is_empty_stock(stock: &Stock) -> bool {
    stock.items_slice().is_empty()
}
fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}
/// Where an inter-region lot is taken from (W1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShipmentSource {
    /// A factory's product warehouse (soda ash, M11 cargo `soda_ash`).
    Warehouse { factory: u64 },
    /// A factory's retained hydrochloric-acid byproduct
    /// (M11 cargo `recovered_hydrochloric_acid`, a corrosive liquid).
    Byproduct { factory: u64 },
    /// The regional depot of goods received from other regions.
    Depot { cargo: String },
    /// MET1d-3 (decision 2): a warehouse lot of ore, limestone or coal (its
    /// `works::LotKey` code), from the place it lies at.
    DepotLot { key: String },
    /// MET1d-3 (decision 2): a works item (charcoal, coke, pig iron), from
    /// the places it lies at.
    WorksItem { item: String },
    /// PET1d-2: the crude in the tank filled by this well, hauled from the
    /// well. On the way it is the works item of its region and family
    /// (`works::crude_item`).
    CrudeTank { well: u64 },
}
/// PET1d-2: the cargo a crude tank is quoted as before its family's item is
/// read from the region.
pub const CRUDE_TANK_CARGO: &str = "crude_oil";
/// MET1d-3: what leaves a region for another on a lot shipment: the M11
/// cargo id the route sees, the regional mass account's part (empty for a
/// works item, which is not in it), the composition-preserving lot, and the
/// freight from the places it lay at to the city (silver).
#[derive(Debug, Clone, PartialEq)]
pub struct LotDispatch {
    pub cargo: String,
    pub stock: Stock,
    pub lot: chemifacta_core::metallurgy::lot::Lot,
    pub haul_silver: u64,
}
/// MET1d-3: the works items that may go to another region (fuel and pig
/// iron; decision 2).
pub const SHIPPABLE_WORKS_ITEMS: [&str; 58] = [
    works::CHARCOAL,
    works::COKE,
    works::PIG_IRON,
    works::LEAD_BULLION,
    // MET3b-2: the silver works' products and the slime it takes.
    works::SILVER_BULLION,
    works::LITHARGE,
    works::POOR_LEAD,
    works::RICH_LEAD,
    works::ANODE_SLIME,
    works::TALLOW,
    works::COCONUT_OIL,
    works::SOAP,
    works::QUICKLIME,
    works::PHOSPHATE_ROCK,
    works::BONE_ASH,
    works::SUPERPHOSPHATE,
    works::HYDROCHLORIC_ACID,
    works::AMMONIUM_SULFATE,
    works::PRECIPITATED_PHOSPHATE,
    works::CAUSTIC_LIQUOR,
    works::CAUSTIC_SODA,
    works::BLEACHING_POWDER,
    works::SLAKED_LIME_ITEM,
    works::GLYCERIN,
    works::LIQUID_AMMONIA,
    // PET1d-2: the petroleum products (crude brought before goes by
    // `shippable_works_item`).
    works::SHALE_CRUDE,
    works::LAMP_OIL,
    works::PARAFFIN_WAX,
    works::NAPHTHA,
    works::HEAVY_OIL,
    // ORG1f: the cake from the tar distillery at the coke ovens, and the dye.
    works::CRUDE_ANTHRACENE,
    works::ALIZARIN_PASTE,
    // POLY1e: crude rubber from the port, and the rubber works' products.
    works::CRUDE_RUBBER,
    works::RUBBER_GOODS,
    works::EBONITE,
    works::BLACK_POWDER,
    works::DYNAMITE,
    // POLY1c-2: the resin chain's products (carried to the city or to a works).
    works::METHANOL,
    works::ACETIC_ACID,
    works::WOOD_TAR,
    works::FORMALIN,
    works::PHENOL,
    works::PHENOLIC_RESIN,
    works::CASEIN_PLASTIC,
    // POLY1d-2: the regenerated cellulose chain's products.
    works::UNBLEACHED_PULP,
    works::DISSOLVING_PULP,
    works::CARBON_DISULFIDE,
    works::RAYON_FIBER,
    works::CELLOPHANE,
    // NUC1d-2: the radiochemical works' products and the residue the radium room works.
    works::URANIUM_YELLOW,
    works::THORIUM_NITRATE,
    works::RARE_EARTH_OXALATE,
    works::RADIUM_CHLORIDE,
    works::RADIOACTIVE_RESIDUE,
    // ELEC4-4: the alumina to a potline of another region.
    works::ALUMINA,
    // MET4: the spelter to a silver works of another region.
    works::ZINC,
    // MET5: tin to a foundry or tinplate works, and mercury, of another region.
    works::TIN,
    works::QUICKSILVER,
];
/// Whether a works item may go to another region: one of
/// `SHIPPABLE_WORKS_ITEMS`, or crude brought from another region.
pub fn shippable_works_item(item: &str) -> bool {
    SHIPPABLE_WORKS_ITEMS.contains(&item) || works::crude_item_parts(item).is_some()
}
/// MET1d-3: the shipment cargo of a warehouse lot's material (None: not
/// shipped).
pub fn lot_cargo(material: &str) -> Option<&'static str> {
    match material {
        "material.hematite_ore" => Some("hematite_ore"),
        "material.limestone_ore" => Some("limestone"),
        "material.coal" => Some("coal"),
        // CER1d: river sand for the glassworks of other regions.
        "material.river_sand" => Some("river_sand"),
        // GEO1d-5: pegmatite ore (the feldspar of the porcelain kiln) between regions.
        "material.pegmatite_ore" => Some("pegmatite_ore"),
        // FIX9: the ores of the dry-cell and nickel benches (ADV1f): freight to
        // the central laboratory's warehouse (region 1), where the benches take
        // ore from.
        "material.manganese_ore" => Some("manganese_ore"),
        "material.nickel_sulfide_ore" => Some("nickel_sulfide_ore"),
        _ => None,
    }
}
/// Physical results of one regional day before the shared economy books it.
/// The planet World books every region's staged day in one economy day.
#[derive(Debug, Clone, PartialEq)]
pub struct StagedDay {
    pub day: u64,
    pub produced: Vec<u64>,
    pub arrived_shipments: Vec<u64>,
    pub environment: chemifacta_environment::DayReport,
    /// Committed material, freight and disposal charges, in booking order.
    pub charges: Vec<(LedgerCategory, u64, String)>,
    /// People whose wages the staged production assumed (crews plus extra).
    pub paid_people: u64,
    /// What each factory did today and why it did not produce (BAL3).
    pub factories: BTreeMap<u64, FactoryDay>,
    /// T1: freight that entered each link today (cargo and nominal load).
    /// Report only.
    pub link_flows: BTreeMap<chemifacta_logistics::LinkId, chemifacta_logistics::LinkFlow>,
    /// ECON2b-1: what the region's works bought from the merchant chemical
    /// markets today, µg of each chemical (its silver is in `charges`).
    pub merchant_purchases: BTreeMap<MerchantChemical, u64>,
    /// ACID2e: safety incidents triggered today in this region.
    pub incidents: Vec<works::IncidentRecord>,
    /// FOR1: the logging camps that moved today. Report only.
    pub camp_moves: Vec<works::CampMove>,
}
/// One factory's day (BAL3 diagnostic): whether it produced, why not, and
/// what each feed port's replenishment did. Report only: never saved and
/// never read by the simulation, so it cannot change any result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryDay {
    pub status: FactoryStatus,
    /// Why the factory did not produce today (None when it produced).
    pub idle: Option<IdleReason>,
    /// Every feed port in factory order (empty for a disabled factory).
    pub feeds: Vec<FeedDay>,
    /// OPS1: the crew drew wages today (running, waiting for feeds or
    /// reassembling, and the silver covered them).
    pub wages_paid: bool,
}
/// Why a factory did not produce on a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleReason {
    /// Switched off by the player.
    Disabled,
    /// At least one feed held less than one full daily lot (see `FeedDay`).
    Feeds,
    /// Every feed was ready, but running costs and wages exceeded the silver
    /// left for today's production (OPS1: or a waiting crew's wages did).
    Funds,
    /// OPS1: resumed by the player; the crew is still being reassembled.
    Reassembling,
    /// HP1e-2: a lead chamber on ammonia found no liquid ammonia in the
    /// warehouse.
    WarehouseAmmonia,
    /// ACID2e: halted by accident damage until repaired.
    Damaged,
}
/// One feed port of a factory on a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedDay {
    pub port: String,
    pub material: Material,
    /// The port held one full daily lot before production.
    pub ready: bool,
    /// What replenishing the port did after production.
    pub replenishment: Replenishment,
    /// OPS1: the day a lot for this port that is still on its way after
    /// today's arrivals arrives (None when no lot is on its way).
    pub arrival_day: Option<u64>,
    /// CH1b: an acid port's source of the lot ordered today (None for other
    /// ports, and when nothing was ordered).
    pub acid_supply: Option<AcidSupply>,
    /// CER1d (the coordinator's answer to question 3, case B): dissolved
    /// species of today's lot the process has no data for (formula, µg),
    /// returned upstream with the water's rest instead of entering the
    /// process [simplification]. Empty for most lots.
    pub bypassed: Vec<(String, u128)>,
}
/// The replenishment of one feed port after production.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Replenishment {
    /// The port still holds one full lot.
    NotNeeded,
    /// A lot for this port is already on its way.
    InTransit,
    /// A new lot was bought (it arrives today at the same node, later
    /// otherwise).
    Procured,
    /// The silver left today does not cover the lot, its freight and the
    /// upstream disposal.
    Funds,
    /// The source refused the lot; `detail` is the model's message.
    Refused { cause: RefusalCause, detail: String },
}
/// Why a source refused a lot (the refusals `advance_day` waits out).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusalCause {
    /// The source holds none of the material (empty lake, exhausted deposit).
    Unavailable,
    /// The deposit holds less ore than one lot needs.
    DepositInsufficient,
    /// The freight route has no capacity left today.
    FreightCapacity,
    /// The environment refused (for example, a river or lake holds less water
    /// than one lot).
    Environment,
    /// T1b: no route is open today (every road between the source and the
    /// factory lies under today's water).
    NoRoute,
    /// T1b.1: the water intake stands within the freeboard of the day's salt
    /// lake or sea (or under it): no fresh water.
    IntakeSalted,
    /// ECON2c: the merchant's outside supply reached this year's limit.
    OutsideCap,
}
/// MET3a-2.2: a place that makes the pyrites cinder (`cinder_sources`).
#[derive(Debug, Clone, PartialEq)]
pub struct CinderSource {
    pub factory: u64,
    pub position: Position,
    /// 1 kg of the cinder as that lead chamber makes it.
    pub lot: chemifacta_core::metallurgy::lot::Lot,
    /// The cinder it made on its last day, kg (0: not on record).
    pub kg_per_day: f64,
}
/// CH1b: a lead-chamber site comparison (`compare_lead_chamber_sites`).
#[derive(Debug, Clone, PartialEq)]
pub struct LeadChamberComparison {
    /// Cheapest first when costed; map order otherwise.
    pub sites: Vec<LeadChamberSite>,
    /// Sites no known source or route serves.
    pub rejected: Vec<NodeId>,
    /// The recorded conversion used, how the plan reproduced it, and the
    /// product acid's H2SO4 mass fraction at it (None: no estimate).
    pub recorded: Option<(
        f64,
        chemifacta_industry::lead_chamber::RecordedConversion,
        f64,
    )>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct LeadChamberSite {
    pub site: NodeId,
    pub position: Position,
    /// Costs per tonne H2SO4 (None without a recorded estimate).
    pub estimate: Option<chemifacta_industry::LeadChamberCandidate>,
}
/// MINE1: where a factory feed's next lot comes from (the screen's
/// procurement line: 「{品目}：倉庫の{品目}を使います」「…鉱床から直接運びます」
/// 「…{都市名} の商人から買います」).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedSupply {
    /// CH1b: a lead-chamber works' acid warehouse in the region; SALT1b-2:
    /// a saltworks' salt warehouse.
    Warehouse { factory: u64 },
    /// The regional warehouse (mined ore, goods from other regions).
    Depot,
    /// Straight from a surveyed deposit.
    Deposit,
    /// The city merchant (or a public source: river intake, lake, sea).
    Merchant,
    /// Water from the factory's intake, brine from the lake: taken at the
    /// source, never from the warehouse.
    Natural,
}
impl FeedSupply {
    pub fn code(self) -> &'static str {
        match self {
            Self::Warehouse { .. } => "warehouse",
            Self::Depot => "depot",
            Self::Deposit => "deposit",
            Self::Merchant => "merchant",
            Self::Natural => "natural",
        }
    }
}
/// MINE1: feeds that may take the regional warehouse's stock.
/// CH1b, SALT1b-2: an acid or salt port takes its own source's whole lot
/// (`procure_own_acid`, `procure_own_salt`), never a formula's share.
fn depot_feed(material: Material) -> bool {
    !matches!(
        material,
        Material::Water | Material::Brine | Material::SulfuricAcid | Material::Salt
    )
}
/// MINE1: the outcome of ordering a feed lot from the regional warehouse.
enum DepotLot {
    NotAvailable,
    Funds,
    Procured {
        transport: u64,
        same_site: Option<Stock>,
    },
}
/// CH1b: the outcome of ordering an acid lot from own acid.
enum OwnAcid {
    /// No own acid holds a lot (or none can be carried today): buy it.
    NotAvailable,
    /// The silver left today does not cover the freight from this source.
    Funds(AcidSupply),
    /// Ordered; `same_site` is the lot when it needs no freight.
    Procured {
        transport: u64,
        same_site: Option<Stock>,
        source: AcidSupply,
    },
}
/// One physically owned purchase, including an untransported actual lot.
struct Procurement {
    cost: u64,
    transport: u64,
    disposal: u64,
    same_site: Option<Stock>,
    /// CER1d: dissolved species the process has no data for, returned
    /// upstream with the rest of the water (empty for most lots).
    bypassed: Stock,
    /// ECON2b-1: the lot as bought from a merchant chemical market.
    chemical: Option<merchant::ChemicalPurchase>,
}

/// A regional day between `begin_stage` and `finish_stage` (W4).
#[derive(Debug, Clone, PartialEq)]
pub struct PendingStage {
    day: u64,
    extra: u64,
    forcing: Option<DayForcing>,
    environment: Option<chemifacta_environment::DayReport>,
    produced: Vec<u64>,
    arrived_shipments: Vec<u64>,
    charges: Vec<(LedgerCategory, u64, String)>,
    factories: BTreeMap<u64, FactoryDay>,
    /// OPS1: people of the region's crews whose wages today's budget holds.
    crews: u64,
    /// T1: freight that entered each link today.
    link_flows: BTreeMap<chemifacta_logistics::LinkId, chemifacta_logistics::LinkFlow>,
    /// ECON2b-1: today's merchant chemical purchases.
    merchant_purchases: BTreeMap<MerchantChemical, u64>,
    /// ACID2e: today's accidents.
    incidents: Vec<works::IncidentRecord>,
    /// ENV2: today's radon sources.
    radon: Vec<chemifacta_environment::RadonEmission>,
    /// FOR1: today's moves of logging camps.
    camp_moves: Vec<works::CampMove>,
}
// Bundled model and prices are immutable compiled inputs. Cache only successful
// construction; invalid bundled inputs still return the original typed error.
fn process_model() -> Result<&'static ProcessModel> {
    static MODEL: std::sync::OnceLock<ProcessModel> = std::sync::OnceLock::new();
    if let Some(model) = MODEL.get() {
        return Ok(model);
    }
    let model = ProcessModel::soda()?;
    let _ = MODEL.set(model);
    Ok(MODEL.get().expect("initialized model"))
}
/// CH1b: CH1a's lead-chamber process model (with the acid solution heat).
fn lead_chamber_model() -> Result<&'static ProcessModel> {
    static MODEL: std::sync::OnceLock<ProcessModel> = std::sync::OnceLock::new();
    if let Some(model) = MODEL.get() {
        return Ok(model);
    }
    let model = ProcessModel::lead_chamber()?;
    let _ = MODEL.set(model);
    Ok(MODEL.get().expect("initialized model"))
}
fn bundled_costs() -> Result<&'static Costs> {
    static COSTS: std::sync::OnceLock<Costs> = std::sync::OnceLock::new();
    if let Some(costs) = COSTS.get() {
        return Ok(costs);
    }
    let costs = Costs::bundled()?;
    let _ = COSTS.set(costs);
    Ok(COSTS.get().expect("initialized costs"))
}
fn stored(s: &SodaSettings) -> [f64; 11] {
    [
        s.flow_scale,
        s.hcl_capture_fraction,
        s.leach_recovery,
        s.black_ash_approach,
        s.ammonia_recovery,
        s.carbonation_temperature_k,
        s.bicarbonate_calcination_temperature_k,
        s.limestone_calcination_temperature_k,
        s.leblanc_furnace_efficiency,
        s.solvay_furnace_efficiency,
        // PROC2 (docs/process/PROC2.md): the fuel model revision; 0 in older
        // saves, 2 in PROC2 saves, 3 since PROC3 (docs/core/PROC3.md).
        f64::from(s.fuel_model_revision),
    ]
}
fn settings(a: [f64; 11]) -> SodaSettings {
    SodaSettings {
        brine_purification: None,
        salt_feed: None,
        flow_scale: a[0],
        hcl_capture_fraction: a[1],
        leach_recovery: a[2],
        black_ash_approach: a[3],
        ammonia_recovery: a[4],
        carbonation_temperature_k: a[5],
        bicarbonate_calcination_temperature_k: a[6],
        limestone_calcination_temperature_k: a[7],
        leblanc_furnace_efficiency: a[8],
        solvay_furnace_efficiency: a[9],
        // Any value but 0, 2 or 3 fails SodaSettings validation or the
        // stored(settings(a)) == a check on load.
        fuel_model_revision: a[10] as u8,
        ammonia_recovery_conditions: None,
        equivalent_preheater_efficiency: None,
    }
}
fn validate_recovery_hardware(conditions: Option<&RecoveryConditions>) -> Result<()> {
    if let Some(c) = conditions {
        if c.absorber.water_ratio_kg_per_kg_feed_water != 1.0 {
            return Err(RegionalError::UnsupportedAbsorberWater);
        }
        ensure(
            (c.contactor.is_some() || c.stage_efficiency == STRIPPER_STAGE_EFFICIENCY)
                && (c.absorber.contactor.is_some()
                    || c.absorber.stage_efficiency == ABSORBER_STAGE_EFFICIENCY),
            "recovery stage efficiencies are fixed apparatus properties",
        )?;
    }
    Ok(())
}
impl RegionalIndustry {
    pub fn new(region: &mut Region) -> Result<Self> {
        Self::new_with(region, None, None)
    }
    /// `new` with the bicarbonates of RES3b in the rivers (`None`: none) and
    /// the town intake rule of FIX14 (`None`: the channel node nearest the city).
    pub fn new_with(
        region: &mut Region,
        hard_water: Option<&chemifacta_environment::HardWater>,
        town_water: Option<&chemifacta_environment::TownWater>,
    ) -> Result<Self> {
        ensure(
            !region.water_is_delegated(),
            "regional runtime required for delegated world",
        )?;
        let topology = PublicScenario::build(region, region.knowledge()).map_err(error)?;
        let mut environment = Environment::from_region_with(
            region.truth(),
            chemifacta_environment::AirModel::bundled()?,
            hard_water,
        )?;
        if let Some(rule) = town_water {
            environment = environment.with_town_water(region.truth(), rule)?;
        }
        if region.truth().day() == 0 {
            let _ = salt::local_traditional_salt_in(&environment, region);
        }
        let mut logistics = LogisticsState::new(topology.catalog, topology.network)?;
        for _ in 0..region.truth().day() {
            logistics.advance_day()?;
        }
        let mut initial = mass(&environment.conservation_audit()?.present)?;
        for d in region.truth().deposits() {
            initial = checked(initial, u128::from(d.remaining()?.0) * 1_000_000)?;
        }
        let mut result = Self {
            seed: region.truth().seed(),
            day: region.truth().day(),
            environment,
            logistics,
            factories: BTreeMap::new(),
            warehouse: BTreeMap::new(),
            transit: BTreeMap::new(),
            next_id: 1,
            initial_mass: Micrograms(initial),
            external_inputs: Stock::default(),
            product_exports: Stock::default(),
            raw_sold: Stock::default(),
            internal_water: Stock::default(),
            industrial_ore: MassInventory::default(),
            process_rounding_ug: 0,
            depot: BTreeMap::new(),
            interregion_out: Stock::default(),
            interregion_in: Stock::default(),
            ocean_inputs: Stock::default(),
            lines: transport::Lines::default(),
            mines: BTreeMap::new(),
            mine_transit: BTreeMap::new(),
            mine_yards: BTreeMap::new(),
            lots_issued: Stock::default(),
            depot_lots: BTreeMap::new(),
            mine_seam_yards: BTreeMap::new(),
            depot_seam_lots: BTreeMap::new(),
            works: BTreeMap::new(),
            input_prices: None,
            merchant_year: None,
            basic_index: None,
            works_store: BTreeMap::new(),
            works_released: BTreeMap::new(),
            works_pending: Vec::new(),
            works_account: works::WorksAccount::default(),
            works_emitted: Stock::default(),
            radon_to_air: false,
            radon_today: Vec::new(),
            camp_moves_today: Vec::new(),
            petroleum: PetroleumWorks::default(),
            works_places: BTreeMap::new(),
            received_lots: BTreeMap::new(),
            carbonized: Default::default(),
            glass_grades: BTreeMap::new(),
            porcelain_grades: BTreeMap::new(),
            liquor_free_nh3_mol: 0.0,
            nitre_order: None,
            explosive_orders: BTreeMap::new(),
            incidents: Vec::new(),
            day_flows: transport::DayFlows::default(),
            public_cache: transport::PublicCache::default(),
        };
        region.delegate_water()?;
        result.sync_projection(region)?;
        result.validate(region)?;
        Ok(result)
    }
    pub fn day(&self) -> u64 {
        self.day
    }
    /// ACID2e, ENV2: the recorded safety incidents.
    pub fn incident_log(&self) -> &[works::IncidentRecord] {
        &self.incidents
    }
    pub fn environment(&self) -> &Environment {
        &self.environment
    }
    pub fn logistics(&self) -> &LogisticsState {
        &self.logistics
    }
    pub fn factories(&self) -> &BTreeMap<u64, Factory> {
        &self.factories
    }
    /// Pair this with a successful world sample debit, exactly once.
    pub fn record_ore_survey(&mut self, ore: &MassInventory) -> Result<()> {
        merge(&mut self.product_exports, &world_stock(ore, Phase::Solid)?)
    }
    pub fn industrial_ore_extracted(&self) -> &MassInventory {
        &self.industrial_ore
    }
    pub fn warehouse(&self) -> &BTreeMap<u64, Stock> {
        &self.warehouse
    }
    pub fn apply_survey(&mut self, region: &mut Region, report: SurveyReport) -> Result<()> {
        region.apply_survey(report)?;
        Ok(())
    }
    fn check_region(&self, region: &Region) -> Result<()> {
        ensure(
            region.truth().seed() == self.seed
                && region.truth().day() == self.day
                && region.water_is_delegated(),
            "regional world identity/day/ownership mismatch",
        )
    }
    fn sync_projection(&mut self, region: &mut Region) -> Result<()> {
        let id = self
            .environment
            .lake_node()
            .ok_or_else(|| error("missing environmental lake"))?;
        let liters = self
            .environment
            .water_node_stock(id)
            .ok_or_else(|| error("missing environmental lake"))?
            .water_mass()
            .0
            / 1_000_000_000;
        region.project_lake_water(WaterLiters(u64::try_from(liters).map_err(error)?))?;
        Ok(())
    }
    pub fn quote_build(
        &self,
        region: &Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
    ) -> Result<FactoryQuote> {
        self.quote_build_sized(region, candidate, route, settings, FactorySize::Pilot)
    }
    pub fn quote_build_sized(
        &self,
        region: &Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
    ) -> Result<FactoryQuote> {
        self.quote_build_scaled(region, candidate, route, settings, size, 1.0)
    }
    #[allow(clippy::too_many_arguments)] // Explicit public quote inputs; existing wrappers stay compatible.
    pub fn quote_build_scaled(
        &self,
        region: &Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
    ) -> Result<FactoryQuote> {
        self.quote_build_intake(
            region,
            candidate,
            route,
            settings,
            size,
            design_factor,
            None,
        )
    }
    /// `quote_build_scaled` with the water intake chosen by its logistics
    /// node (OPS1 design 3); None takes the default intake. A node that is
    /// not one of the site's intake choices is refused.
    #[allow(clippy::too_many_arguments)] // quote_build_scaled plus the intake.
    pub fn quote_build_intake(
        &self,
        region: &Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
    ) -> Result<FactoryQuote> {
        self.quote_build_design(
            region,
            candidate,
            FactoryDesign::Soda {
                route,
                settings: Box::new(settings),
            },
            size,
            design_factor,
            intake,
            None,
        )
    }
    /// Boundary quote helper that applies caller-supplied `PurificationSettings`
    /// to an ammonia-route train without disclosing true source composition.
    #[allow(clippy::too_many_arguments)] // quote_build_intake plus purification settings.
    pub fn quote_build_with_purification(
        &self,
        region: &Region,
        candidate: NodeId,
        route: SodaRoute,
        mut settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
    ) -> Result<FactoryQuote> {
        self.apply_purification(region, route, &mut settings, purification)?;
        self.quote_build_intake(
            region,
            candidate,
            route,
            settings,
            size,
            design_factor,
            intake,
        )
    }
    pub fn apply_purification(
        &self,
        region: &Region,
        route: SodaRoute,
        settings: &mut SodaSettings,
        purification: Option<PurificationSettings>,
    ) -> Result<()> {
        let Some(conditions) = purification else {
            return Ok(());
        };
        if route != SodaRoute::Solvay {
            return Err(error(
                "brine purification applies to the ammonia route only",
            ));
        }
        // SALT1b-2 (decision 4b): every region, region 6 included.
        settings.brine_purification = Some(self.source_brine_design_with(region, conditions)?);
        Ok(())
    }
    /// LOC2: Player-facing construction quote using only the latest water
    /// sample analysis in `region.knowledge()` (never reading true lake stock).
    /// Returns [`KnownFactoryQuote::UnanalysedBrine`] when an ammonia-route site
    /// in a brine region lacks all four core dissolved-salt measurements.
    #[allow(clippy::too_many_arguments)] // quote_build_with_purification bound to player knowledge.
    pub fn quote_build_known(
        &self,
        region: &Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
    ) -> Result<KnownFactoryQuote> {
        self.quote_build_known_with_prices(
            region,
            candidate,
            route,
            settings,
            size,
            design_factor,
            intake,
            purification,
            None,
        )
    }
    /// SALT1b-4: `quote_build_known` with the planet's merchant prices.
    #[allow(clippy::too_many_arguments)]
    pub fn quote_build_known_with_prices(
        &self,
        region: &Region,
        candidate: NodeId,
        route: SodaRoute,
        mut settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
        prices: Option<MerchantPrices>,
    ) -> Result<KnownFactoryQuote> {
        if let Some(conditions) = purification {
            if route != SodaRoute::Solvay {
                return Err(error(
                    "brine purification applies to the ammonia route only",
                ));
            }
            conditions.validate().map_err(error)?;
        }
        // SALT1b-2 (decision 4b): region 6 like the others.
        if route == SodaRoute::Solvay {
            let conditions = match purification {
                Some(c) => c,
                None => PurificationSettings::bundled().map_err(error)?,
            };
            conditions.validate().map_err(error)?;
            if let Some(analyzed) = brine::analyzed_brine_design(region, conditions)? {
                settings.brine_purification = Some(analyzed.design);
                let quote = self.quote_build_design(
                    region,
                    candidate,
                    FactoryDesign::Soda {
                        route,
                        settings: Box::new(settings),
                    },
                    size,
                    design_factor,
                    intake,
                    prices,
                )?;
                return Ok(KnownFactoryQuote::Estimated {
                    quote: Box::new(quote),
                    brine_analysis_day: Some(analyzed.day),
                });
            }
            return self.quote_unanalysed_solvay(region, candidate, settings, size, design_factor);
        }
        let quote = self.quote_build_design(
            region,
            candidate,
            FactoryDesign::Soda {
                route,
                settings: Box::new(settings),
            },
            size,
            design_factor,
            intake,
            prices,
        )?;
        Ok(KnownFactoryQuote::Estimated {
            quote: Box::new(quote),
            brine_analysis_day: None,
        })
    }
    fn dissolved_salt_settings(
        &self,
        region: &Region,
        route: SodaRoute,
        mut settings: SodaSettings,
        purification: Option<PurificationSettings>,
        prices: Option<MerchantPrices>,
    ) -> Result<SodaSettings> {
        if route != SodaRoute::Solvay {
            return Err(error(
                "dissolved salt brine applies to the ammonia route only",
            ));
        }
        let conditions = match purification {
            Some(c) => c,
            None => PurificationSettings::bundled().map_err(error)?,
        };
        conditions.validate().map_err(error)?;
        settings.brine_purification =
            Some(self.merchant_dissolved_salt_design(region, conditions, prices)?);
        Ok(settings)
    }
    /// SALT1c: Player-facing construction quote for Solvay, allowing `dissolved_salt`
    /// (`merchant_dissolved_salt_design`, public merchant salt per SALT1b-3 without
    /// requiring lake water analysis).
    #[allow(clippy::too_many_arguments)]
    pub fn quote_build_known_with_salt(
        &self,
        region: &Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
        dissolved_salt: bool,
        prices: Option<MerchantPrices>,
    ) -> Result<KnownFactoryQuote> {
        if !dissolved_salt {
            return self.quote_build_known_with_prices(
                region,
                candidate,
                route,
                settings,
                size,
                design_factor,
                intake,
                purification,
                prices,
            );
        }
        let settings =
            self.dissolved_salt_settings(region, route, settings, purification, prices.clone())?;
        let quote = self.quote_build_design(
            region,
            candidate,
            FactoryDesign::Soda {
                route,
                settings: Box::new(settings),
            },
            size,
            design_factor,
            intake,
            prices,
        )?;
        Ok(KnownFactoryQuote::Estimated {
            quote: Box::new(quote),
            brine_analysis_day: None,
        })
    }
    /// SALT1c (LOC2): Player-facing saltworks construction quote bound strictly
    /// to analyzed lake brine (`DissolvedComponentMgPerWaterLiter`), never true lake stock.
    pub fn quote_saltworks_known(
        &self,
        region: &Region,
        candidate: NodeId,
        conditions: chemifacta_industry::saltworks::SaltworksConditions,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
    ) -> Result<KnownFactoryQuote> {
        size.dimensions_scaled(design_factor)?;
        conditions.validate().map_err(error)?;
        self.check_region(region)?;
        let topology = self.planning_topology(region)?;
        Self::check_candidate_topology(region, &topology, candidate)?;
        if !topology
            .terminals
            .iter()
            .any(|t| t.material == Material::Brine && t.known(region.knowledge()))
        {
            return Err(RegionalError::MissingSource(Material::Brine));
        }
        if let Some((stock, day)) = brine::analyzed_brine_stock(region)? {
            let quote = self.quote_build_design_with_brine(
                region,
                candidate,
                FactoryDesign::Saltworks(conditions),
                size,
                design_factor,
                intake,
                None,
                Some(stock),
            )?;
            return Ok(KnownFactoryQuote::Estimated {
                quote: Box::new(quote),
                brine_analysis_day: Some(day),
            });
        }
        Ok(KnownFactoryQuote::UnanalysedBrine(UnanalysedBrineQuote {
            candidate,
            position: topology.network.nodes()[&candidate].position,
            method: FactoryMethod::Saltworks,
            size,
            capacity_factor: design_factor,
            feeds: Vec::new(),
            acid_supply: None,
        }))
    }
    fn check_candidate_topology(
        region: &Region,
        topology: &PublicScenario,
        candidate: NodeId,
    ) -> Result<()> {
        if let Some(node) = topology.network.nodes().get(&candidate) {
            let terrain = region.truth().terrain();
            let floor = chemifacta_industry::public::site_floor_mm(region).map_err(error)?;
            if terrain
                .cell_at(node.position)
                .and_then(|c| terrain.elevation_mm(c))
                .is_none_or(|h| h < floor)
            {
                return Err(RegionalError::SiteTooLow);
            }
        }
        ensure(
            topology.candidates.contains(&candidate),
            "unknown public candidate",
        )?;
        Ok(())
    }
    fn check_plan_demands(
        topology: &PublicScenario,
        region: &Region,
        plan: &SolvedDesign,
    ) -> Result<()> {
        for demand in &plan.demands {
            if matches!(
                demand.material,
                Material::Product
                    | Material::SolidWaste
                    | Material::LiquidWaste
                    | Material::RecoveredAcid
            ) {
                continue;
            }
            if !topology
                .terminals
                .iter()
                .any(|t| t.material == demand.material && t.known(region.knowledge()))
            {
                return Err(RegionalError::MissingSource(demand.material));
            }
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn collect_plan_feeds(
        topology: &PublicScenario,
        region: &Region,
        candidate: NodeId,
        plan: &SolvedDesign,
        transport: &[chemifacta_industry::TransportContribution],
        product_kg_per_day: f64,
        prices: Option<MerchantPrices>,
        merchant_salt: Option<&salt::MerchantSalt>,
        include_water: bool,
    ) -> Result<(Vec<Feed>, BTreeMap<String, Stock>)> {
        let mut feeds = Vec::new();
        let mut outputs = BTreeMap::new();
        for load in &plan.loads {
            let stock = load_stock(load, product_kg_per_day)?;
            if mass(&stock)? == 0 {
                continue;
            }
            if !load.incoming {
                outputs.insert(load.port.clone(), stock);
                continue;
            }
            if !load.transport_required {
                continue;
            }
            let material = plan.classify(load)?;
            if !include_water && material == Material::Water {
                continue;
            }
            let contribution = transport
                .iter()
                .find(|c| c.demand.material == material)
                .ok_or_else(|| error("missing process freight"))?;
            let source = topology
                .terminals
                .iter()
                .find(|t| {
                    t.material == material
                        && t.node == contribution.counterparty
                        && t.known(region.knowledge())
                })
                .ok_or_else(|| error("missing surveyed source"))?
                .clone();
            let request = FreightRequest {
                from: source.node,
                to: candidate,
                cargo: material.cargo().into(),
                amount: FreightGrams(
                    u64::try_from(mass(&stock)?.div_ceil(1_000_000)).map_err(error)?,
                ),
                metric: RouteMetric::Cost,
            };
            let route = topology.network.route(&topology.catalog, &request)?;
            // CH1b / BAL7b: imported nitre and merchant sulfuric acid at the region's merchant price.
            let mut silver_per_kg = (matches!(material, Material::Nitre | Material::SulfuricAcid)
                && source.origin == Origin::Public)
                .then(|| {
                    prices.as_ref().map(|p| match material {
                        Material::Nitre => p.nitre_per_kg,
                        Material::SulfuricAcid => p.sulfuric_acid_per_kg,
                        _ => unreachable!(),
                    })
                })
                .flatten();
            // SALT1b-2 (decision 2): the merchant's salt lot holding the
            // port's daily halite, at the merchant's price.
            let mut merchant_lot = None;
            if material == Material::Salt && source.origin == Origin::Public {
                let merchant = merchant_salt.ok_or(RegionalError::MissingSource(Material::Salt))?;
                let port =
                    salt::SaltPort::from_port(&load.port).ok_or_else(|| error("salt feed port"))?;
                merchant_lot = Some(port.lot(&merchant.template, &stock)?);
                silver_per_kg = Some(merchant.silver_per_kg);
            }
            feeds.push(Feed {
                port: load.port.clone(),
                material,
                source,
                daily_stock: stock,
                route,
                stock: Stock::default(),
                silver_per_kg,
                merchant_lot,
            });
        }
        Ok((feeds, outputs))
    }
    fn quote_unanalysed_solvay(
        &self,
        region: &Region,
        candidate: NodeId,
        mut settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
    ) -> Result<KnownFactoryQuote> {
        size.dimensions_scaled(design_factor)?;
        validate_recovery_hardware(settings.ammonia_recovery_conditions.as_ref())?;
        ensure(
            settings.equivalent_preheater_efficiency.is_none(),
            "a works has its apparatus, not equivalent internals",
        )?;
        self.check_region(region)?;
        let topology = self.planning_topology(region)?;
        Self::check_candidate_topology(region, &topology, candidate)?;
        if !topology
            .terminals
            .iter()
            .any(|t| t.material == Material::Brine && t.known(region.knowledge()))
        {
            return Err(RegionalError::MissingSource(Material::Brine));
        }
        settings.brine_purification = None;
        settings.fuel_model_revision = 3;
        settings.leblanc_furnace_efficiency = 0.0;
        settings.solvay_furnace_efficiency = 0.0;
        let plan = SolvedDesign::soda(SodaRoute::Solvay, settings)?;
        Self::check_plan_demands(&topology, region, &plan)?;
        let costs = bundled_costs()?;
        let evaluator = Evaluator {
            network: &topology.network,
            catalog: &topology.catalog,
            knowledge: region.knowledge(),
            terminals: &topology.terminals,
            costs,
            product_t_per_day: 1.0,
        };
        let eval = evaluator.evaluate(
            plan.soda.as_ref().expect("solvay process plan"),
            &[candidate],
        )?;
        let chosen = eval
            .candidates
            .first()
            .ok_or_else(|| error("no compatible surveyed transport route"))?;
        let (feeds, _) = Self::collect_plan_feeds(
            &topology,
            region,
            candidate,
            &plan,
            &chosen.transport,
            1000.0,
            None,
            None,
            false,
        )?;
        if plan.demands.iter().any(|d| d.material == Material::Water) {
            let map = IntakeMap {
                network: &topology.network,
                catalog: &topology.catalog,
                terminals: &topology.terminals,
                shores: &topology.shores,
            };
            let ints = self.intake_rule().water_intakes_on(
                region,
                &map,
                candidate,
                &[WaterLot {
                    liters: 1,
                    grams: 1000,
                }],
                OperationSettings::bundled()?,
            )?;
            if ints.is_empty() {
                return Err(RegionalError::NoWaterIntake);
            }
        }
        Ok(KnownFactoryQuote::UnanalysedBrine(UnanalysedBrineQuote {
            candidate,
            position: chosen.position,
            method: FactoryMethod::Ammonia,
            size,
            capacity_factor: design_factor,
            feeds,
            acid_supply: None,
        }))
    }
    /// CH1b: the quote of any factory design. A lead chamber needs the
    /// region's merchant prices (its nitre may come from the city merchant).
    #[allow(clippy::too_many_arguments)] // quote_build_intake with a general design.
    pub fn quote_build_design(
        &self,
        region: &Region,
        candidate: NodeId,
        design: FactoryDesign,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        prices: Option<MerchantPrices>,
    ) -> Result<FactoryQuote> {
        self.quote_build_design_with_brine(
            region,
            candidate,
            design,
            size,
            design_factor,
            intake,
            prices,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn quote_build_design_with_brine(
        &self,
        region: &Region,
        candidate: NodeId,
        design: FactoryDesign,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        prices: Option<MerchantPrices>,
        analyzed_saltworks_brine: Option<Stock>,
    ) -> Result<FactoryQuote> {
        // CH1b: a runtime saved before the lead-chamber cargo quotes as if it
        // had adopted them (building does adopt them).
        if matches!(design, FactoryDesign::LeadChamber(_))
            && let Some(adopted) = self.adopting_process_cargo()?
        {
            return adopted.quote_build_design(
                region,
                candidate,
                design,
                size,
                design_factor,
                intake,
                prices,
            );
        }
        let mut design = design;
        size.dimensions_scaled(design_factor)?;
        // SALT1b-3: a sulfate works is designed for the city merchant's salt
        // (unless the caller gives the salt it will use).
        if let FactoryDesign::Soda {
            route: SodaRoute::Leblanc,
            settings,
        } = &mut design
            && settings.salt_feed.is_none()
        {
            let merchant = self
                .merchant_salt(region, prices.clone())?
                .ok_or(RegionalError::MissingSource(Material::Salt))?;
            settings.salt_feed = Some(
                salt::salt_feed_design(&merchant.template)?
                    .ok_or(RegionalError::MissingSource(Material::Salt))?,
            );
        }
        if let FactoryDesign::Soda { settings, .. } = &design {
            validate_recovery_hardware(settings.ammonia_recovery_conditions.as_ref())?;
            // R3c: equivalent internals belong to an estimate from records,
            // never to a works (it is not stored either).
            ensure(
                settings.equivalent_preheater_efficiency.is_none(),
                "a works has its apparatus, not equivalent internals",
            )?;
        }
        self.check_region(region)?;
        // T1: the public map plus the lines the player built.
        let topology = self.planning_topology(region)?;
        // T1b.1: a factory stands the freeboard above the day's water (a
        // point of the map that is too low is refused by this code, not as
        // an unknown candidate).
        Self::check_candidate_topology(region, &topology, candidate)?;
        if let FactoryDesign::Soda {
            route: SodaRoute::Solvay,
            settings,
        } = &mut design
        {
            // SALT1b-3: a works dissolving salt needs no brine source.
            let dissolved = settings
                .brine_purification
                .as_ref()
                .is_some_and(|p| p.dissolved_salt);
            if !dissolved
                && !topology
                    .terminals
                    .iter()
                    .any(|t| t.material == Material::Brine && t.known(region.knowledge()))
            {
                return Err(RegionalError::MissingSource(Material::Brine));
            }
            // SALT1b-2 (decision 4b): region 6 too; its lake's brine is the
            // saturated liquor at the boundary (`lake_brine_view`).
            if settings.brine_purification.is_none() {
                settings.brine_purification = Some(self.source_brine_design(region)?);
            }
            // Future works use the existing lime-metered fuel rules.
            settings.fuel_model_revision = 3;
            settings.leblanc_furnace_efficiency = 0.0;
            settings.solvay_furnace_efficiency = 0.0;
        }
        let capacity_settings = CapacitySettings::bundled()?;
        let mut costs = bundled_costs()?.clone();
        if let Some(ref p) = prices {
            costs.sulfuric_acid_per_kg = p.sulfuric_acid_per_kg;
        }
        let costs = &costs;
        // ECON2b-1: the city's merchant chemical market as a new works meets
        // it (None before the markets).
        let market = prices.as_ref().and_then(|p| p.market.clone());
        let labor = crate::EconomyConfig::bundled()?.labor_per_equipment_day;
        let (
            plan,
            capacity,
            crew,
            settings,
            lead_chamber,
            saltworks,
            equipment_count,
            construction,
        ) = match &design {
            FactoryDesign::Soda { route, settings } => {
                let model = process_model()?;
                let plan = SolvedDesign::soda(*route, settings.as_ref().clone())?;
                let capacity = capacity_settings.evaluate_scaled(
                    model,
                    *route,
                    settings,
                    size,
                    design_factor,
                )?;
                // BAL6 P6: the crew follows the design rating.
                let crew = capacity_settings.crew_scaled(
                    model,
                    *route,
                    settings,
                    size,
                    design_factor,
                    &capacity,
                )?;
                let graph = settings.flowsheet(model, *route)?;
                // The standard train uses PILOT cylinders; sized trains
                // apply the existing M7 cylinder preset to the same
                // computational flowsheet.
                let equipment_count = chemifacta_industry::capital::installed_equipment_count(
                    graph.nodes.len() as u64,
                    *route,
                    settings,
                )?;
                let construction = construction_silver(
                    model,
                    *route,
                    settings,
                    size,
                    design_factor,
                    capacity.purification_equipment.as_ref(),
                    capacity
                        .direct_heat_equipment
                        .as_deref()
                        .unwrap_or_default(),
                )?;
                (
                    plan,
                    capacity,
                    crew,
                    settings.as_ref().clone(),
                    None,
                    None,
                    equipment_count,
                    construction,
                )
            }
            FactoryDesign::LeadChamber(conditions) => {
                conditions.validate().map_err(error)?;
                let design = LeadChamberDesign {
                    conditions: *conditions,
                    sulfur_kg_per_day: capacity_settings
                        .lead_chamber_sulfur_kg_per_day(size, design_factor)?,
                };
                let plan = SolvedDesign::lead_chamber(&design)?;
                let lc = plan.lead_chamber.as_ref().expect("lead-chamber plan");
                let capacity = capacity_settings.lead_chamber_capacity(
                    design.sulfur_kg_per_day,
                    lc.metrics.product_h2so4_kg_per_day,
                );
                let crew = capacity_settings.crew_for(
                    design.sulfur_kg_per_day,
                    capacity_settings.lead_chamber_sulfur_kg_per_day(FactorySize::Pilot, 1.0)?,
                )?;
                let equipment_count = lead_chamber_equipment_count(&design)?;
                let construction = lead_chamber_construction_silver(&design)?;
                (
                    plan,
                    capacity,
                    crew,
                    SodaSettings::default(),
                    Some(design),
                    None,
                    equipment_count,
                    construction,
                )
            }
            FactoryDesign::Saltworks(conditions) => {
                let (plan, design) = match analyzed_saltworks_brine {
                    Some(stock) => salt::saltworks_quote_for_stock(
                        region,
                        &stock,
                        conditions,
                        size,
                        design_factor,
                    )?,
                    None => {
                        self.saltworks_quote(region, &topology, conditions, size, design_factor)?
                    }
                };
                let capacity = salt::saltworks_capacity(&plan);
                let crew = capacity::Crew {
                    crew_per_shift: design.installation.crew,
                    shifts_per_day: 1,
                };
                let equipment_count = salt::saltworks_equipment_count(&design.installation);
                let construction = design.installation.construction_silver;
                (
                    plan,
                    capacity,
                    crew,
                    SodaSettings::default(),
                    None,
                    Some(design),
                    equipment_count,
                    construction,
                )
            }
        };
        let method = design.method();
        let product_kg_per_day = capacity.product_kg_per_day;
        let product_t_per_day = product_kg_per_day / 1000.0;
        let crew_count = crew.crew_count()?;
        Self::check_plan_demands(&topology, region, &plan)?;
        let evaluator = Evaluator {
            network: &topology.network,
            catalog: &topology.catalog,
            knowledge: region.knowledge(),
            terminals: &topology.terminals,
            costs,
            product_t_per_day,
        };
        let (position, transport) = match (&plan.soda, &plan.lead_chamber) {
            _ if plan.saltworks.is_some() => evaluator.transport_at(&plan.demands, candidate)?,
            (Some(soda), _) => {
                let eval = evaluator.evaluate(soda, &[candidate])?;
                let chosen = eval
                    .candidates
                    .first()
                    .ok_or_else(|| error("no compatible surveyed transport route"))?;
                (chosen.position, chosen.transport.clone())
            }
            (None, Some(lc)) => {
                let prices = prices
                    .as_ref()
                    .ok_or_else(|| error("a lead chamber needs merchant prices"))?;
                let eval =
                    evaluator.evaluate_lead_chamber(lc, &[candidate], prices.nitre_per_kg)?;
                let chosen = eval
                    .candidates
                    .first()
                    .ok_or_else(|| error("no compatible surveyed transport route"))?;
                (chosen.position, chosen.transport.clone())
            }
            _ => return Err(error("factory design without a process")),
        };
        // SALT1b-2 (decision 2): a salt port buys the city merchant's salt.
        let merchant_salt = if plan.demands.iter().any(|d| d.material == Material::Salt) {
            Some(
                self.merchant_salt(region, prices.clone())?
                    .ok_or(RegionalError::MissingSource(Material::Salt))?,
            )
        } else {
            None
        };
        let (mut feeds, outputs) = Self::collect_plan_feeds(
            &topology,
            region,
            candidate,
            &plan,
            &transport,
            product_kg_per_day,
            prices,
            merchant_salt.as_ref(),
            true,
        )?;
        // OPS1: the water of every water port comes from one chosen intake.
        let water_liters_per_day = feeds
            .iter()
            .filter(|f| f.material == Material::Water)
            .map(|f| water_liters(&f.daily_stock))
            .try_fold(0u64, |sum, liters| {
                sum.checked_add(liters?)
                    .ok_or_else(|| error("water overflow"))
            })?;
        let mut intakes = Vec::new();
        let mut chosen_intake = None;
        if water_liters_per_day > 0 {
            intakes = self.water_intakes_in(region, &topology, candidate, &feeds)?;
            let index = match intake {
                Some(node) => intakes
                    .iter()
                    .position(|o| o.node == node)
                    .ok_or_else(|| error("unknown water intake"))?,
                None => default_intake(
                    &intakes,
                    water_liters_per_day,
                    OperationSettings::bundled()?.intake_default_flow_ratio,
                )
                .ok_or(RegionalError::NoWaterIntake)?,
            };
            let option = &intakes[index];
            let terminal = intake_terminal(region, option)?;
            for feed in feeds.iter_mut().filter(|f| f.material == Material::Water) {
                feed.route = topology.network.route(
                    &topology.catalog,
                    &FreightRequest {
                        from: option.node,
                        to: candidate,
                        cargo: Material::Water.cargo().into(),
                        amount: FreightGrams(
                            u64::try_from(mass(&feed.daily_stock)?.div_ceil(1_000_000))
                                .map_err(error)?,
                        ),
                        metric: RouteMetric::Cost,
                    },
                )?;
                feed.source = terminal.clone();
            }
            chosen_intake = Some(index);
        } else {
            ensure(intake.is_none(), "this process takes no water")?;
        }
        // CH1b: own acid first (the warehouses and the depot as they are now).
        let acid_supply = feeds
            .iter()
            .find(|f| f.material == Material::SulfuricAcid)
            .map(|f| self.acid_supply_for(f, None))
            .transpose()?;
        // ECON2b-1: merchant acid and ammonia at the mean price of this
        // works' own day added to today's market.
        let merchant_costs = match &market {
            Some(book) => merchant::quote_feeds(
                &mut feeds,
                book,
                acid_supply.is_some_and(|s| s != AcidSupply::Merchant),
            )?,
            None => BTreeMap::new(),
        };
        let mut operating = crew_count
            .checked_mul(labor)
            .ok_or_else(|| error("labor overflow"))?;
        for feed in &feeds {
            let own_acid = feed.material == Material::SulfuricAcid
                && acid_supply.is_some_and(|s| s != AcidSupply::Merchant);
            operating = operating
                .checked_add(if own_acid {
                    0
                } else if let Some(&cost) = merchant_costs.get(&feed.port) {
                    cost
                } else {
                    purchase_cost(feed, costs)?
                })
                .and_then(|n| n.checked_add(feed.route.cost_microcredits.div_ceil(1_000_000)))
                .ok_or_else(|| error("operating cost overflow"))?;
        }
        let disposal = disposal_cost(&outputs, costs)?;
        operating = operating
            .checked_add(disposal)
            .and_then(|n| {
                n.checked_add(
                    charge_value(
                        plan.external_heating_gj_per_t * product_kg_per_day / 1000.0
                            * costs.external_heat_per_gj,
                    )
                    .ok()?,
                )
            })
            .ok_or_else(|| error("operating cost overflow"))?;
        Ok(FactoryQuote {
            candidate,
            position,
            method,
            construction_silver: construction,
            product_kg_per_day,
            size,
            capacity_factor: design_factor,
            capacity,
            crew_per_shift: crew.crew_per_shift,
            shifts_per_day: crew.shifts_per_day,
            crew_count,
            equipment_count,
            feeds,
            outputs,
            operating_silver_per_day: operating,
            settings,
            intakes,
            intake: chosen_intake,
            water_liters_per_day,
            upkeep_silver_per_day: match &saltworks {
                Some(design) => OperationSettings::bundled()?
                    .saltworks_upkeep_per_day(construction, design.floor_upkeep_per_year()?),
                None => OperationSettings::bundled()?.factory_upkeep_per_day(method, construction),
            },
            lead_chamber,
            saltworks,
            acid_supply,
        })
    }
    /// CH1b (LOC1's rule): the sites of a lead-chamber works of `size` and
    /// `design_factor` at the pilot-basis `conditions`, compared by the
    /// variable cost per tonne of H2SO4 (raw materials, heat, waste and
    /// freight; no construction or wages, as the soda comparison).
    /// `conversion` is the player's recorded estimate of 「硫酸になる割合」
    /// for these conditions (`Notebook::predict_lead_chamber`); without one
    /// the sites come without costs: a cost is never computed from the true
    /// model's conversion.
    #[allow(clippy::too_many_arguments)] // The quote inputs plus the estimate.
    pub fn compare_lead_chamber_sites(
        &self,
        region: &Region,
        conditions: LeadChamberPilotConditions,
        size: FactorySize,
        design_factor: f64,
        prices: MerchantPrices,
        conversion: Option<f64>,
    ) -> Result<LeadChamberComparison> {
        if let Some(adopted) = self.adopting_process_cargo()? {
            return adopted.compare_lead_chamber_sites(
                region,
                conditions,
                size,
                design_factor,
                prices,
                conversion,
            );
        }
        self.check_region(region)?;
        conditions.validate().map_err(error)?;
        let design = LeadChamberDesign {
            conditions,
            sulfur_kg_per_day: CapacitySettings::bundled()?
                .lead_chamber_sulfur_kg_per_day(size, design_factor)?,
        };
        let topology = self.planning_topology(region)?;
        let Some(conversion) = conversion else {
            return Ok(LeadChamberComparison {
                sites: topology
                    .candidates
                    .iter()
                    .map(|&site| LeadChamberSite {
                        site,
                        position: topology.network.nodes()[&site].position,
                        estimate: None,
                    })
                    .collect(),
                rejected: Vec::new(),
                recorded: None,
            });
        };
        let model = lead_chamber_model()?;
        let (plan, recorded) =
            chemifacta_industry::lead_chamber::LeadChamberPlan::solve_at_conversion(
                model,
                design.settings(model)?,
                conversion,
            )?;
        let mut costs = bundled_costs()?.clone();
        // ECON2b-1: the nitre pot's merchant acid at the mean price of this
        // works' day added to today's market.
        costs.sulfuric_acid_per_kg = match &prices.market {
            Some(book) => {
                let pot_kg = plan
                    .loads
                    .iter()
                    .filter(|l| l.port == chemifacta_industry::lead_chamber::POT_ACID_PORT)
                    .map(|l| l.mass_kg_per_t_product)
                    .sum::<f64>()
                    * plan.metrics.product_h2so4_kg_per_day
                    / 1000.0;
                book.quote(MerchantChemical::SulfuricAcid, pot_kg)
                    .map_err(error)?
                    .silver_per_kg
            }
            None => prices.sulfuric_acid_per_kg,
        };
        let evaluation = Evaluator {
            network: &topology.network,
            catalog: &topology.catalog,
            knowledge: region.knowledge(),
            terminals: &topology.terminals,
            costs: &costs,
            product_t_per_day: plan.metrics.product_h2so4_kg_per_day / 1000.0,
        }
        .evaluate_lead_chamber(&plan, &topology.candidates, prices.nitre_per_kg)?;
        Ok(LeadChamberComparison {
            sites: evaluation
                .candidates
                .into_iter()
                .map(|c| LeadChamberSite {
                    site: c.site,
                    position: c.position,
                    estimate: Some(c),
                })
                .collect(),
            rejected: evaluation.rejected.into_iter().map(|r| r.site).collect(),
            recorded: Some((
                conversion,
                recorded,
                plan.metrics.product_acid_mass_fraction,
            )),
        })
    }
    /// CH1b: this runtime with the process cargo it lacks (a runtime saved
    /// before the lead-chamber cargo); None when it has them all.
    fn adopting_process_cargo(&self) -> Result<Option<Self>> {
        let extended =
            PublicScenario::with_process_cargo(self.logistics.catalog()).map_err(error)?;
        if &extended == self.logistics.catalog() {
            return Ok(None);
        }
        let mut next = self.clone();
        next.logistics.migrate_catalog(extended)?;
        Ok(Some(next))
    }
    /// CH1b: the own acid sources that hold `h2so4_ug` of H2SO4 now, in the
    /// order they are used: the region's lead-chamber warehouses (lowest
    /// factory id first), then the depot of acid from other regions.
    fn own_acid_sources(&self, h2so4_ug: u128) -> Result<Vec<AcidSupply>> {
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let mut sources = Vec::new();
        for (id, f) in &self.factories {
            if f.product() == FactoryProduct::SulfuricAcid
                && self
                    .warehouse
                    .get(id)
                    .is_some_and(|w| w.mass(&h2so4).0 >= h2so4_ug)
            {
                sources.push(AcidSupply::Warehouse { factory: *id });
            }
        }
        if self
            .depot
            .get(Material::SulfuricAcid.cargo())
            .is_some_and(|d| d.mass(&h2so4).0 >= h2so4_ug)
        {
            sources.push(AcidSupply::Depot);
        }
        Ok(sources)
    }
    /// CH1b: where factory `id`'s acid port would take its next lot from now
    /// (None when the factory takes no acid).
    pub fn factory_acid_supply(&self, id: u64) -> Result<Option<AcidSupply>> {
        let factory = self
            .factories
            .get(&id)
            .ok_or_else(|| error("missing factory"))?;
        let Some(feed) = factory
            .feeds
            .iter()
            .find(|f| f.material == Material::SulfuricAcid && !factory.retired_pot_feed(f))
        else {
            return Ok(None);
        };
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let need = feed.daily_stock.mass(&h2so4).0;
        Ok(Some(
            self.acid_sources_for(factory, need)?
                .first()
                .copied()
                .unwrap_or(AcidSupply::Merchant),
        ))
    }
    /// CH1b: the own acid sources of `factory`'s acid port in the order they
    /// are used (`procure_own_acid`): the region's lead-chamber warehouses by
    /// factory id (the factory's own included), then the depot.
    fn acid_sources_for(&self, factory: &Factory, need: u128) -> Result<Vec<AcidSupply>> {
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let mut sources = Vec::new();
        if factory.product() == FactoryProduct::SulfuricAcid
            && self
                .warehouse
                .get(&factory.id)
                .is_some_and(|w| w.mass(&h2so4).0 >= need)
        {
            sources.push(AcidSupply::Warehouse {
                factory: factory.id,
            });
        }
        sources.extend(self.own_acid_sources(need)?);
        sources.sort_by_key(|s| match s {
            AcidSupply::Warehouse { factory } => (0, *factory),
            AcidSupply::Depot => (1, 0),
            AcidSupply::Merchant => (2, 0),
        });
        sources.dedup();
        Ok(sources)
    }
    /// CH1b: where `feed` (an acid feed) would take its next lot from now.
    fn acid_supply_for(&self, feed: &Feed, _today: Option<u64>) -> Result<AcidSupply> {
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        Ok(self
            .own_acid_sources(feed.daily_stock.mass(&h2so4).0)?
            .first()
            .copied()
            .unwrap_or(AcidSupply::Merchant))
    }
    fn intake_rule(&self) -> IntakeRule<'_> {
        IntakeRule {
            environment: &self.environment,
        }
    }
    fn intake_salted(
        &self,
        region: &Region,
        position: Position,
        settings: &OperationSettings,
    ) -> Result<bool> {
        self.intake_rule().intake_salted(region, position, settings)
    }
}
/// T1c: the OPS1/T1b.1 water-intake rule over an environment (a regional
/// runtime's, or one built for a location study).
impl IntakeRule<'_> {
    /// T1b.1: the lowest elevation (mm) a fresh-water intake may stand at
    /// today: the day's salt lake (dissolved solids over the fresh-water
    /// limit of `settings`) and sea level plus the site freeboard
    /// (`chemifacta_industry::SiteRules`). None when the region holds no salt
    /// water.
    fn intake_floor_mm(
        &self,
        region: &Region,
        settings: &OperationSettings,
    ) -> Result<Option<u32>> {
        let terrain = region.truth().terrain();
        let mut level = terrain.sea_level_mm();
        if let Some(lake) = self.environment.lake_node() {
            let stock = self
                .environment
                .water_node_stock(lake)
                .ok_or_else(|| error("missing environmental lake"))?;
            if dissolved_mg_per_kg(stock)? > settings.fresh_water_max_dissolved_mg_per_kg {
                let lake = terrain
                    .lake_geometry(region.lake_water_projection())?
                    .surface_elevation_mm;
                level = Some(level.map_or(lake, |sea| sea.max(lake)));
            }
        }
        let rules = chemifacta_industry::SiteRules::bundled()?;
        Ok(level.map(|l| rules.floor_mm(l)))
    }
    /// T1b.1: the intake at `position` stands below today's intake floor.
    fn intake_salted(
        &self,
        region: &Region,
        position: Position,
        settings: &OperationSettings,
    ) -> Result<bool> {
        let Some(floor) = self.intake_floor_mm(region, settings)? else {
            return Ok(false);
        };
        let terrain = region.truth().terrain();
        Ok(terrain
            .cell_at(position)
            .and_then(|c| terrain.elevation_mm(c))
            .is_none_or(|h| h < floor))
    }
}
impl RegionalIndustry {
    /// OPS1 design 3: the water intakes a factory at `candidate` may draw
    /// its daily water from. Sources are the public river intake points and
    /// the lake or sea shore point; a source qualifies when its natural flow
    /// (river: one day of its catchment's water; lake: one day of the
    /// reaches flowing into it; sea: no limit) covers the daily withdrawal of
    /// the water `feeds`. The nearest by road come first (ties by node), at
    /// most `intake_candidates` of them. Sources without a road are left out.
    fn water_intakes_in(
        &self,
        region: &Region,
        topology: &PublicScenario,
        candidate: NodeId,
        feeds: &[Feed],
    ) -> Result<Vec<IntakeOption>> {
        self.water_intakes_with(
            region,
            topology,
            candidate,
            feeds,
            OperationSettings::bundled()?,
        )
    }
    /// `water_intakes_in` under explicit settings (tests).
    fn water_intakes_with(
        &self,
        region: &Region,
        topology: &PublicScenario,
        candidate: NodeId,
        feeds: &[Feed],
        settings: &OperationSettings,
    ) -> Result<Vec<IntakeOption>> {
        let mut lots = Vec::new();
        for feed in feeds.iter().filter(|f| f.material == Material::Water) {
            lots.push(WaterLot {
                liters: water_liters(&feed.daily_stock)?,
                grams: u64::try_from(mass(&feed.daily_stock)?.div_ceil(1_000_000))
                    .map_err(error)?,
            });
        }
        let map = IntakeMap {
            network: &topology.network,
            catalog: &topology.catalog,
            terminals: &topology.terminals,
            shores: &topology.shores,
        };
        self.intake_rule()
            .water_intakes_on(region, &map, candidate, &lots, settings)
    }
    /// T1c: `IntakeRule::default_water_intake_on` with this runtime's
    /// environment.
    pub fn default_water_intake_on(
        &self,
        region: &Region,
        map: &IntakeMap<'_>,
        candidate: NodeId,
        lots: &[WaterLot],
    ) -> Result<Option<IntakeOption>> {
        self.intake_rule()
            .default_water_intake_on(region, map, candidate, lots)
    }
}
/// T1c: the OPS1/T1b.1 water-intake rule over an environment (a regional
/// runtime's, or one built for a location study).
impl IntakeRule<'_> {
    /// T1c: the OPS1 default intake (design 3: fresh sources whose flow
    /// covers the withdrawal, standing the T1b.1 freeboard above the day's
    /// salt water, nearest by road; the nearest with `intake_default_flow_ratio`
    /// times the withdrawal, else the largest flow) of a factory at
    /// `candidate` drawing `lots` of water a day, on any public map: the
    /// construction quote uses it on the runtime's map, the location study
    /// (Godot) on its own, so both carry the water from the same intake.
    /// None when no source qualifies.
    pub fn default_water_intake_on(
        &self,
        region: &Region,
        map: &IntakeMap<'_>,
        candidate: NodeId,
        lots: &[WaterLot],
    ) -> Result<Option<IntakeOption>> {
        let settings = OperationSettings::bundled()?;
        let mut intakes = self.water_intakes_on(region, map, candidate, lots, settings)?;
        let withdrawal = lots.iter().try_fold(0u64, |sum, lot| {
            sum.checked_add(lot.liters)
                .ok_or_else(|| error("water overflow"))
        })?;
        Ok(
            default_intake(&intakes, withdrawal, settings.intake_default_flow_ratio)
                .map(|i| intakes.swap_remove(i)),
        )
    }
    fn water_intakes_on(
        &self,
        region: &Region,
        map: &IntakeMap<'_>,
        candidate: NodeId,
        lots: &[WaterLot],
        settings: &OperationSettings,
    ) -> Result<Vec<IntakeOption>> {
        let topology = map;
        let mut withdrawal = 0u64;
        let mut grams = 0u64;
        for lot in lots {
            withdrawal = withdrawal
                .checked_add(lot.liters)
                .ok_or_else(|| error("water overflow"))?;
            grams = grams
                .checked_add(lot.grams)
                .ok_or_else(|| error("water overflow"))?;
        }
        let grid = self
            .environment
            .world_grid()
            .ok_or_else(|| error("missing environmental grid"))?;
        let liters = |micrograms: u128| u64::try_from(micrograms / 1_000_000_000).map_err(error);
        let mut sources = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for t in topology.terminals {
            if t.material != Material::Water || t.origin != Origin::Public || !seen.insert(t.node) {
                continue;
            }
            let position = topology.network.nodes()[&t.node].position;
            let Some(node) = grid.water_node_at(position) else {
                continue;
            };
            let Some(holdup) = self.environment.reach_min_daily_flow(node) else {
                continue;
            };
            sources.push((
                t.node,
                position,
                WaterSourceKind::River,
                node,
                liters(holdup.0)?,
            ));
        }
        // The sea is never an intake (it is never fresh, design 3); a region
        // whose terminal water body is the sea has no lake source.
        if let (None, Some(lake), Some(&shore)) = (
            region.truth().terrain().sea_level_mm(),
            self.environment.lake_node(),
            topology.shores.values().next(),
        ) {
            let inflow = self.environment.tributary_min_daily_flow(lake)?.0;
            sources.push((
                shore,
                topology.network.nodes()[&shore].position,
                WaterSourceKind::Lake,
                lake,
                liters(inflow)?,
            ));
        }
        // The day's floor (`intake_salted`), once for every source.
        let floor = self.intake_floor_mm(region, settings)?;
        let mut reachable = Vec::new();
        for (node, position, kind, water_node, flow) in sources {
            if flow < withdrawal {
                continue;
            }
            // T1b.1: an intake within the freeboard of the day's salt lake or
            // sea takes salt water (backflow, intrusion), not fresh water.
            let terrain = region.truth().terrain();
            if floor.is_some_and(|floor| {
                terrain
                    .cell_at(position)
                    .and_then(|c| terrain.elevation_mm(c))
                    .is_none_or(|h| h < floor)
            }) {
                continue;
            }
            // Only fresh water (coordinator decision B): a salt lake or the
            // sea would become free distilled water through the upstream
            // purification approximation.
            let dissolved = dissolved_mg_per_kg(
                self.environment
                    .water_node_stock(water_node)
                    .ok_or_else(|| error("missing water node"))?,
            )?;
            if dissolved > settings.fresh_water_max_dissolved_mg_per_kg {
                continue;
            }
            let length_mm = if node == candidate {
                0
            } else {
                match topology.network.route(
                    topology.catalog,
                    &FreightRequest {
                        from: node,
                        to: candidate,
                        cargo: Material::Water.cargo().into(),
                        amount: FreightGrams(grams.max(1)),
                        metric: RouteMetric::Distance,
                    },
                ) {
                    Ok(q) => q.length_mm,
                    Err(chemifacta_logistics::LogisticsError::NoRoute) => continue,
                    Err(e) => return Err(e.into()),
                }
            };
            reachable.push((length_mm, node, position, kind, water_node, flow, dissolved));
        }
        reachable.sort_by_key(|r| (r.0, r.1, r.3));
        reachable.truncate(settings.intake_candidates);
        let mut options = Vec::with_capacity(reachable.len());
        for (length_mm, node, position, kind, water_node, flow, dissolved) in reachable {
            let mut transport_silver_per_day = 0u64;
            let mut transport_days = 0u64;
            for lot in lots {
                let quote = topology.network.route(
                    topology.catalog,
                    &FreightRequest {
                        from: node,
                        to: candidate,
                        cargo: Material::Water.cargo().into(),
                        amount: FreightGrams(lot.grams),
                        metric: RouteMetric::Cost,
                    },
                )?;
                transport_silver_per_day = transport_silver_per_day
                    .checked_add(quote.cost_microcredits.div_ceil(1_000_000))
                    .ok_or_else(|| error("freight overflow"))?;
                transport_days = transport_days.max(quote.duration_seconds.div_ceil(86400).max(1));
            }
            options.push(IntakeOption {
                node,
                position,
                kind,
                water_node,
                flow_liters_per_day: flow,
                dissolved_mg_per_kg: dissolved,
                distance_km: length_mm as f64 / 1e6,
                transport_silver_per_day,
                transport_days,
            });
        }
        Ok(options)
    }
}
impl RegionalIndustry {
    /// The water intake a factory draws from (OPS1): its water ports' source,
    /// as saved with the factory. Saves from before OPS1 keep the intake they
    /// were built with (the M13 node under the source point). None when the
    /// factory takes no water.
    pub fn factory_intake(&self, id: u64) -> Result<Option<(NodeId, WaterSourceKind, u32)>> {
        let factory = self
            .factories
            .get(&id)
            .ok_or_else(|| error("missing factory"))?;
        let Some(feed) = factory.feeds.iter().find(|f| f.material == Material::Water) else {
            return Ok(None);
        };
        Ok(Some(match feed.source.origin {
            Origin::Lake(_) => (
                feed.source.node,
                WaterSourceKind::Lake,
                self.environment
                    .lake_node()
                    .ok_or_else(|| error("lake source"))?,
            ),
            _ => (
                feed.source.node,
                WaterSourceKind::River,
                self.environment
                    .world_grid()
                    .and_then(|g| {
                        g.water_node_at(
                            self.logistics.network().nodes()[&feed.source.node].position,
                        )
                    })
                    .ok_or_else(|| error("mapped water intake"))?,
            ),
        }))
    }
    pub fn build(
        &mut self,
        region: &mut Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        economy: &mut Economy,
    ) -> Result<u64> {
        self.build_sized(
            region,
            candidate,
            route,
            settings,
            FactorySize::Pilot,
            economy,
        )
    }
    pub fn build_sized(
        &mut self,
        region: &mut Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        economy: &mut Economy,
    ) -> Result<u64> {
        self.build_scaled(region, candidate, route, settings, size, 1.0, economy)
    }
    #[allow(clippy::too_many_arguments)] // Mirror the quote API plus its transactional account.
    pub fn build_scaled(
        &mut self,
        region: &mut Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        economy: &mut Economy,
    ) -> Result<u64> {
        self.build_scaled_in(
            region,
            candidate,
            route,
            settings,
            size,
            design_factor,
            economy,
            crate::LedgerRegion::HOME,
        )
    }
    /// `build_scaled` with the construction cost booked to a planet region (W1).
    #[allow(clippy::too_many_arguments)] // build_scaled plus the ledger region.
    pub fn build_scaled_in(
        &mut self,
        region: &mut Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        economy: &mut Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.build_intake_in(
            region,
            candidate,
            route,
            settings,
            size,
            design_factor,
            None,
            economy,
            ledger_region,
        )
    }
    /// `build_scaled_in` with the water intake chosen as in
    /// `quote_build_intake` (OPS1). The intake is saved with the factory as
    /// the source of its water ports.
    #[allow(clippy::too_many_arguments)] // build_scaled_in plus the intake.
    pub fn build_intake_in(
        &mut self,
        region: &mut Region,
        candidate: NodeId,
        route: SodaRoute,
        settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        economy: &mut Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.build_design_in(
            region,
            candidate,
            FactoryDesign::Soda {
                route,
                settings: Box::new(settings),
            },
            size,
            design_factor,
            intake,
            None,
            economy,
            ledger_region,
        )
    }
    /// Boundary build helper that applies caller-supplied `PurificationSettings`
    /// to an ammonia-route train without exposing source composition outside.
    #[allow(clippy::too_many_arguments)] // build_intake_in plus purification settings.
    pub fn build_with_purification_in(
        &mut self,
        region: &mut Region,
        candidate: NodeId,
        route: SodaRoute,
        mut settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
        economy: &mut Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        self.apply_purification(region, route, &mut settings, purification)?;
        self.build_intake_in(
            region,
            candidate,
            route,
            settings,
            size,
            design_factor,
            intake,
            economy,
            ledger_region,
        )
    }
    /// SALT1c: Boundary build helper for Solvay with optional `dissolved_salt`
    /// (uses `merchant_dissolved_salt_design` and merchant salt prices).
    #[allow(clippy::too_many_arguments)]
    pub fn build_with_purification_and_salt_in(
        &mut self,
        region: &mut Region,
        candidate: NodeId,
        route: SodaRoute,
        mut settings: SodaSettings,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        purification: Option<PurificationSettings>,
        dissolved_salt: bool,
        prices: Option<MerchantPrices>,
        economy: &mut Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        if dissolved_salt {
            settings = self.dissolved_salt_settings(
                region,
                route,
                settings,
                purification,
                prices.clone(),
            )?;
        } else {
            self.apply_purification(region, route, &mut settings, purification)?;
        }
        self.build_design_in(
            region,
            candidate,
            FactoryDesign::Soda {
                route,
                settings: Box::new(settings),
            },
            size,
            design_factor,
            intake,
            prices,
            economy,
            ledger_region,
        )
    }
    /// CH1b: `build_intake_in` of any design (`quote_build_design`).
    #[allow(clippy::too_many_arguments)] // build_intake_in with a general design and prices.
    pub fn build_design_in(
        &mut self,
        region: &mut Region,
        candidate: NodeId,
        design: FactoryDesign,
        size: FactorySize,
        design_factor: f64,
        intake: Option<NodeId>,
        prices: Option<MerchantPrices>,
        economy: &mut Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let quote = self.quote_build_design(
            region,
            candidate,
            design,
            size,
            design_factor,
            intake,
            prices,
        )?;
        let mut next = match quote.lead_chamber {
            // CH1b: the lead-chamber cargo is adopted with the first works.
            Some(_) => self
                .adopting_process_cargo()?
                .unwrap_or_else(|| self.clone()),
            None => self.clone(),
        };
        let mut world = region.clone();
        let mut account = economy.clone();
        // T1b: today's map (surveyed links, today's water) without replacing
        // the links, reservations or stock of lots on their way.
        next.refresh_public(&world)?;
        let id = world
            .truth()
            .facilities()
            .iter()
            .map(|f| f.id)
            .max()
            .unwrap_or(0)
            .max(next.next_id)
            .checked_add(1)
            .ok_or_else(|| error("facility id overflow"))?;
        let site = SiteId(
            world
                .truth()
                .sites()
                .iter()
                .map(|s| s.id.0)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or_else(|| error("site id overflow"))?,
        );
        world.place_site(Site {
            id: site,
            position: quote.position,
            kind: SiteKind::IndustrialPlant,
            facility_ids: vec![],
        })?;
        world.place_facility(Facility {
            id,
            site,
            position: quote.position,
        })?;
        account.expense_in(
            LedgerCategory::Construction,
            quote.construction_silver,
            crate::saved::method(quote.method),
            ledger_region,
        )?;
        next.factories.insert(
            id,
            Factory {
                id,
                site: candidate,
                position: quote.position,
                method: quote.method,
                start_day: account.day() + 1,
                status: FactoryStatus::Waiting,
                waiting_days: 0,
                product_kg_per_day: quote.product_kg_per_day,
                size: quote.size,
                capacity_factor: quote.capacity_factor,
                purification_installation: PurificationInstallation::bought(
                    &quote.capacity,
                    quote.construction_silver,
                ),
                capacity: quote.capacity,
                crew_per_shift: quote.crew_per_shift,
                shifts_per_day: quote.shifts_per_day,
                crew_count: quote.crew_count,
                operating_silver_per_day: quote.operating_silver_per_day,
                feeds: quote.feeds,
                outputs: quote.outputs,
                byproducts: Stock::default(),
                keep_cinder: false,
                ammonia_nox: false,
                gas_fed: false,
                produced_days: 0,
                enabled: true,
                settings: stored(&quote.settings),
                brine_purification: quote.settings.brine_purification.clone(),
                ammonia_recovery_conditions: quote.settings.ammonia_recovery_conditions,
                equipment_count: quote.equipment_count,
                crew_ready_day: None,
                lead_chamber: quote.lead_chamber,
                merchant_last: BTreeMap::new(),
                ammonia_makeup: None,
                saltworks: quote.saltworks,
                salt_feed: quote.settings.salt_feed.clone(),
                hcl_absorber: None,
                damaged: None,
                process_cache: ProcessCache::default(),
            },
        );
        next.next_id = id + 1;
        next.warehouse.insert(id, Stock::default());
        next.validate(&world)?;
        *self = next;
        *region = world;
        *economy = account;
        Ok(id)
    }
    /// ACID2d-2: daily NaCl mass fed to a Leblanc (`Sulfate`) factory, kg/day.
    pub fn leblanc_salt_kg_per_day(&self, id: u64) -> Result<f64> {
        let f = self
            .factories
            .get(&id)
            .ok_or_else(|| error("missing factory"))?;
        if f.method != FactoryMethod::Sulfate {
            return Err(RegionalError::Works(
                works::WorksRefusal::InvalidHclAbsorber,
            ));
        }
        let salt_feed = f
            .feeds
            .iter()
            .find(|fd| fd.material == Material::Salt)
            .ok_or_else(|| error("leblanc factory missing salt feed"))?;
        let nacl = Chemical::new("NaCl", Phase::Solid)?;
        let kg = salt_feed
            .daily_stock
            .entries()
            .get(&nacl)
            .map_or(0, |m| m.0) as f64
            / 1e9;
        if kg > 0.0 {
            Ok(kg)
        } else {
            Ok(mass(&salt_feed.daily_stock)? as f64 / 1e9)
        }
    }

    /// ACID2d-2: quote construction silver and water bounds `(cost_silver, default_kg_day, max_kg_day)`
    /// for a Leblanc factory's optional HCl absorption tower.
    pub fn hcl_absorber_quote(&self, id: u64) -> Result<(u64, f64, f64)> {
        let cfg = &works::WorksSettings::bundled()?.hcl_absorber;
        let nacl_kg = self.leblanc_salt_kg_per_day(id)?;
        let tower_m3 = cfg.tower_m3_per_t_nacl_per_day * (nacl_kg / 1000.0);
        let cost = ((tower_m3 * cfg.silver_per_m3 as f64).ceil() as u64).max(1);
        Ok((
            cost,
            cfg.default_water_per_kg_nacl * nacl_kg,
            cfg.max_water_per_kg_nacl * nacl_kg,
        ))
    }

    /// ACID2d-2 「塩酸の吸収塔を付ける（建設費 %s 銀）」: attach packed HCl absorber to Leblanc factory.
    pub fn add_hcl_absorber(
        &mut self,
        id: u64,
        region: &Region,
        economy: &mut Economy,
        ledger_region: crate::LedgerRegion,
    ) -> Result<u64> {
        let cfg = &works::WorksSettings::bundled()?.hcl_absorber;
        let (cost, _, _) = self.hcl_absorber_quote(id)?;
        let f_existing = self
            .factories
            .get(&id)
            .ok_or_else(|| error("missing factory"))?;
        if f_existing.method != FactoryMethod::Sulfate || f_existing.hcl_absorber.is_some() {
            return Err(RegionalError::Works(
                works::WorksRefusal::InvalidHclAbsorber,
            ));
        }
        let mut next = self.clone();
        let mut account = economy.clone();
        account.expense_in(
            LedgerCategory::Construction,
            cost,
            crate::saved::LEDGER_CONSTRUCTION,
            ledger_region,
        )?;
        let f = next
            .factories
            .get_mut(&id)
            .ok_or_else(|| error("missing factory"))?;
        f.hcl_absorber = Some(HclAbsorberState {
            construction_silver: cost,
            water_per_kg_nacl: cfg.default_water_per_kg_nacl,
            last_recovered_kg_per_day: 0.0,
            last_hcl_mass_fraction: 0.0,
            last_emitted_hcl_kg_per_day: 0.0,
            last_recovery_fraction: 0.0,
        });
        next.validate(region)?;
        *self = next;
        *economy = account;
        Ok(cost)
    }

    /// ACID2d-2 「吸収塔の水 %s t/日」: update absorber water flow (kg/day), validated in `0..=5 * daily_nacl_kg`.
    pub fn set_hcl_absorber_water(&mut self, id: u64, water_kg_per_day: f64) -> Result<()> {
        let cfg = &works::WorksSettings::bundled()?.hcl_absorber;
        let nacl_kg = self.leblanc_salt_kg_per_day(id)?;
        let max_kg = cfg.max_water_per_kg_nacl * nacl_kg;
        if !(water_kg_per_day.is_finite()
            && water_kg_per_day >= 0.0
            && water_kg_per_day <= max_kg + 1e-6)
        {
            return Err(RegionalError::Works(
                works::WorksRefusal::InvalidHclAbsorber,
            ));
        }
        let f = self
            .factories
            .get_mut(&id)
            .ok_or_else(|| error("missing factory"))?;
        let abs = f.hcl_absorber.as_mut().ok_or(RegionalError::Works(
            works::WorksRefusal::InvalidHclAbsorber,
        ))?;
        abs.water_per_kg_nacl = (water_kg_per_day / nacl_kg).clamp(0.0, cfg.max_water_per_kg_nacl);
        Ok(())
    }
    /// OPS1 「休止」 (false) and 「再開」 (true): see `pause` and `resume`.
    /// MET1b-2: keep (or dispose of) the pyrites cinder of a pyrite-fired
    /// lead chamber. Applies from the next day's run.
    pub fn set_keep_cinder(&mut self, id: u64, keep: bool) -> Result<()> {
        let f = self
            .factories
            .get_mut(&id)
            .ok_or_else(|| error("missing factory"))?;
        let pyrite = f.lead_chamber.as_ref().is_some_and(|d| {
            d.conditions.source == chemifacta_core::sulfuric_acid::SulfurSource::Pyrite
        });
        ensure(
            !keep || pyrite,
            "only a pyrite-fired lead chamber has cinder",
        )?;
        f.keep_cinder = keep;
        Ok(())
    }
    /// MET2b-3: a sulfur-fired lead chamber takes its sulfur from the gas of a
    /// copper smelter on its cell (`gas_fed`) instead of buying it. Applies
    /// from the next day's run; the sulfur in its feed stays.
    pub fn set_lead_chamber_gas_fed(&mut self, id: u64, gas_fed: bool) -> Result<()> {
        let f = self
            .factories
            .get_mut(&id)
            .ok_or_else(|| error("missing factory"))?;
        let sulfur = f.lead_chamber.as_ref().is_some_and(|d| {
            d.conditions.source == chemifacta_core::sulfuric_acid::SulfurSource::Sulfur
        });
        ensure(
            !gas_fed || sulfur,
            "only a sulfur-fired lead chamber can take a smelter's gas",
        )?;
        ensure(
            !gas_fed
                || f.feeds.iter().any(|d| {
                    d.material == Material::Sulfur && d.daily_stock.items_slice().len() == 1
                }),
            "the chamber has no single-species sulfur feed",
        )?;
        f.gas_fed = gas_fed;
        Ok(())
    }
    /// HP1e-2 「窒素の酸化物」: take a lead chamber's nitrogen oxides from
    /// ammonia (`ammonia`) or from its nitre pot. Applies from the next
    /// day's run. The pot's nitre and acid ports are retired (their stocks
    /// stay with the works) or restored; the steam water, the cake and the
    /// exit gas follow the boundary (`chamber_nox`).
    pub fn set_lead_chamber_ammonia(&mut self, id: u64, ammonia: bool) -> Result<()> {
        let costs = bundled_costs()?;
        let mut f = self
            .factories
            .get(&id)
            .ok_or_else(|| error("missing factory"))?
            .clone();
        ensure(
            f.lead_chamber.is_some(),
            "only a lead chamber has a nitre pot",
        )?;
        if f.ammonia_nox == ammonia {
            return Ok(());
        }
        let share = |f: &Factory| -> Result<u64> {
            let mut silver = disposal_cost(&f.outputs, costs)?;
            for feed in &f.feeds {
                if feed.daily_stock.entries().is_empty() {
                    continue;
                }
                silver = silver
                    .checked_add(purchase_cost(feed, costs)?)
                    .and_then(|v| v.checked_add(feed.route.cost_microcredits.div_ceil(1_000_000)))
                    .ok_or_else(|| error("operating cost overflow"))?;
            }
            Ok(silver)
        };
        let before = share(&f)?;
        f.ammonia_nox = ammonia;
        f.process_cache = ProcessCache::default();
        let plan = f.solved()?;
        for feed in &mut f.feeds {
            let load = plan
                .loads
                .iter()
                .find(|l| l.incoming && l.transport_required && l.port == feed.port);
            feed.daily_stock = match load {
                Some(load) => load_stock(load, f.product_kg_per_day)?,
                None => Stock::default(),
            };
            if load.is_some() {
                let mut request = feed.route.request.clone();
                request.amount = FreightGrams(
                    u64::try_from(mass(&feed.daily_stock)?.div_ceil(1_000_000)).map_err(error)?,
                );
                feed.route = self
                    .logistics
                    .network()
                    .route(self.logistics.catalog(), &request)?;
            }
        }
        let mut outputs = BTreeMap::new();
        for load in plan.loads.iter().filter(|l| !l.incoming) {
            let stock = load_stock(load, f.product_kg_per_day)?;
            if mass(&stock)? > 0 {
                outputs.insert(load.port.clone(), stock);
            }
        }
        f.outputs = outputs;
        let after = share(&f)?;
        f.operating_silver_per_day = f
            .operating_silver_per_day
            .saturating_sub(before)
            .saturating_add(after);
        self.factories.insert(id, f);
        Ok(())
    }
    /// MET1c: kept pyrites cinder in the depot, µg (the ledger's unit).
    pub fn cinder_micrograms(&self) -> Result<u128> {
        self.depot.get(CINDER_CARGO).map_or(Ok(0), mass)
    }
    /// Kept pyrites cinder in the depot, g.
    pub fn cinder_grams(&self) -> Result<u64> {
        let m = self.depot.get(CINDER_CARGO).map_or(Ok(0), mass)?;
        u64::try_from(m / 1_000_000).map_err(error)
    }
    /// MET1b-2: issue `grams` of the kept cinder as a composition-preserving
    /// lot (iron(III) oxide as hematite, unburnt pyrite) for ironmaking.
    pub fn issue_cinder_lot(
        &mut self,
        grams: u64,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot> {
        self.issue_cinder_micrograms(u128::from(grams) * 1_000_000)
    }
    /// MET1c: `issue_cinder_lot` by the ledger's own unit (µg), for bench
    /// samples weighed to the milligram.
    pub fn issue_cinder_micrograms(
        &mut self,
        take: u128,
    ) -> Result<chemifacta_core::metallurgy::lot::Lot> {
        let stock = self
            .depot
            .get(CINDER_CARGO)
            .cloned()
            .ok_or_else(|| error("no cinder in the depot"))?;
        let total = mass(&stock)?;
        ensure(take > 0 && take <= total, "issue exceeds the kept cinder")?;
        let portion = portion(&stock, take, total)?;
        let lot = cinder_lot_of(&portion)?;
        let mut rest = stock;
        subtract(&mut rest, &portion)?;
        merge(&mut self.lots_issued, &portion)?;
        if mass(&rest)? == 0 {
            self.depot.remove(CINDER_CARGO);
        } else {
            self.depot.insert(CINDER_CARGO.into(), rest);
        }
        Ok(lot)
    }
    /// MET3a-2.1: the lot `take` µg of the kept cinder would be, without
    /// issuing it (the cinder's composition is the record of the lead
    /// chamber that made it). None when the depot holds none.
    pub fn preview_cinder_lot(
        &self,
        take: u128,
    ) -> Result<Option<chemifacta_core::metallurgy::lot::Lot>> {
        let Some(stock) = self.depot.get(CINDER_CARGO) else {
            return Ok(None);
        };
        let total = mass(stock)?;
        if total == 0 || take == 0 {
            return Ok(None);
        }
        let take = take.min(total);
        Ok(Some(cinder_lot_of(&portion(stock, take, total)?)?))
    }
    /// MET3a-2.2: where the pyrites cinder of this region is made: one entry
    /// per pyrite-fired lead chamber that keeps its cinder, with the cinder's
    /// composition (1 kg) as that chamber's last day made it (the depot's
    /// kept cinder when the chamber has no output on record) and the cinder it
    /// made that day, kg. A chamber that made no cinder yet and an empty
    /// depot give no entry: the composition is not known before the first.
    pub fn cinder_sources(&self) -> Result<Vec<CinderSource>> {
        let e = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
        let mut out = Vec::new();
        for (id, f) in &self.factories {
            if f.method != FactoryMethod::LeadChamber || !f.keep_cinder {
                continue;
            }
            let from_output = match f
                .outputs
                .get(chemifacta_industry::lead_chamber::RESIDUE_PORT)
            {
                Some(residue) => {
                    let (cinder, _) = split_cinder(residue)?;
                    (mass(&cinder)? > 0).then_some(cinder)
                }
                None => None,
            };
            let (stock, kg_per_day) = match (from_output, self.depot.get(CINDER_CARGO)) {
                (Some(cinder), _) => {
                    let kg = mass(&cinder)? as f64 / 1e9;
                    (cinder, kg)
                }
                (None, Some(kept)) if mass(kept)? > 0 => (kept.clone(), 0.0),
                _ => continue,
            };
            let lot = cinder_lot_of(&stock)?;
            let kg = lot.mass_kg(&e).map_err(error)?;
            if kg.is_nan() || kg <= 0.0 {
                continue;
            }
            out.push(CinderSource {
                factory: *id,
                position: f.position,
                lot: lot.scaled(1.0 / kg),
                kg_per_day,
            });
        }
        Ok(out)
    }
    pub fn set_enabled(&mut self, id: u64, enabled: bool) -> Result<()> {
        if enabled {
            self.resume(id).map(|_| ())
        } else {
            self.pause(id)
        }
    }
    /// OPS1 「休止」: the crew is disbanded. The factory draws no wages and
    /// buys nothing, but keeps paying its upkeep. Pausing a paused factory
    /// changes nothing.
    pub fn pause(&mut self, id: u64) -> Result<()> {
        let f = self
            .factories
            .get_mut(&id)
            .ok_or_else(|| error("missing factory"))?;
        f.enabled = false;
        f.status = FactoryStatus::Stopped;
        f.crew_ready_day = None;
        Ok(())
    }
    /// OPS1 「再開」 of a paused factory: the crew is reassembled for
    /// `crew_reassembly_days` days, starting today (the next day this region
    /// advances), with wages and without production. Returns the first day
    /// the factory may produce. Resuming a running factory changes nothing.
    pub fn resume(&mut self, id: u64) -> Result<u64> {
        let today = self
            .day
            .checked_add(1)
            .ok_or_else(|| error("day overflow"))?;
        let days = OperationSettings::bundled()?.crew_reassembly_days;
        let f = self
            .factories
            .get_mut(&id)
            .ok_or_else(|| error("missing factory"))?;
        if f.enabled {
            return Ok(f.crew_ready_day.unwrap_or(today).max(today));
        }
        let ready = today
            .checked_add(days)
            .ok_or_else(|| error("day overflow"))?;
        f.enabled = true;
        f.status = FactoryStatus::Waiting;
        f.waiting_days = 0;
        f.crew_ready_day = (days > 0).then_some(ready);
        Ok(ready)
    }
    pub fn advance_day(
        &mut self,
        region: &mut Region,
        economy: &mut Economy,
    ) -> Result<RegionalDayReport> {
        self.advance_day_with_equipment(region, economy, 0)
    }
    pub fn advance_day_with_equipment(
        &mut self,
        region: &mut Region,
        economy: &mut Economy,
        extra_equipment_count: u64,
    ) -> Result<RegionalDayReport> {
        self.advance_day_with_logistics(region, economy, extra_equipment_count, &mut [])
    }
    /// Advance host-owned legacy/outgoing freight in the same fixed stage.
    /// Separate M11 states retain their own reservations, not shared capacity.
    pub fn advance_day_with_logistics(
        &mut self,
        region: &mut Region,
        economy: &mut Economy,
        extra_equipment_count: u64,
        external: &mut [LogisticsState],
    ) -> Result<RegionalDayReport> {
        let mut budget = Self::day_budget(economy, extra_equipment_count)?;
        let mut next = self.clone();
        let mut world = region.clone();
        let mut account = economy.clone();
        let mut freight = external.to_vec();
        let mut pending = next.begin_stage(
            &mut world,
            &account,
            extra_equipment_count,
            &mut freight,
            &mut budget,
        )?;
        next.stage_environment(&mut pending)?;
        let staged = next.finish_stage(&mut world, pending)?;
        let economy_report =
            Self::book_days(&mut account, &[(crate::LedgerRegion::HOME, &staged)])?;
        if !economy_report.fertilizer_deliveries.is_empty() {
            let city = world
                .truth()
                .cities()
                .first()
                .ok_or_else(|| error("region city"))?
                .position;
            for d in &economy_report.fertilizer_deliveries {
                if d.region == crate::LedgerRegion::HOME.region {
                    next.receive_fertilizer_feedstock(d.feedstock, d.micrograms, city)?;
                }
            }
        }
        *self = next;
        *region = world;
        *economy = account;
        external.clone_from_slice(&freight);
        Ok(RegionalDayReport {
            day: economy.day(),
            produced: staged.produced,
            arrived_shipments: staged.arrived_shipments,
            environment: staged.environment,
            economy: economy_report,
            factories: staged.factories,
            link_flows: staged.link_flows,
            incidents: staged.incidents,
        })
    }
    /// Silver that today's production in every region may commit before any
    /// booking: funds less the next loan repayment and the host's extra
    /// (LAB) equipment wages. Computed once per planet day.
    pub fn day_budget(economy: &Economy, extra_equipment_count: u64) -> Result<u64> {
        let extra_labor = extra_equipment_count
            .checked_mul(economy.labor_quote(1)?)
            .ok_or_else(|| error("labor overflow"))?;
        Ok(economy
            .funds()
            .saturating_sub(economy.next_repayment_due())
            .saturating_sub(extra_labor))
    }
    /// Physical stages of one day in fixed order (world -> production -> M11
    /// -> M13), drawing committed costs from the shared `budget`. Nothing is
    /// booked: pass the result to `book_days` once per economy day. Atomic:
    /// on error self, region, external freight and budget are unchanged.
    /// `extra_equipment_count` is the host's extra paid people (home region).
    pub fn stage_day(
        &mut self,
        region: &mut Region,
        economy: &Economy,
        extra_equipment_count: u64,
        external: &mut [LogisticsState],
        budget: &mut u64,
    ) -> Result<StagedDay> {
        let mut next = self.clone();
        let mut world = region.clone();
        let mut freight = external.to_vec();
        let mut funds = *budget;
        let mut pending = next.begin_stage(
            &mut world,
            economy,
            extra_equipment_count,
            &mut freight,
            &mut funds,
        )?;
        next.stage_environment(&mut pending)?;
        let staged = next.finish_stage(&mut world, pending)?;
        *self = next;
        *region = world;
        external.clone_from_slice(&freight);
        *budget = funds;
        Ok(staged)
    }
    /// W4: the first part of `stage_day` in place: world, production and
    /// regional freight, drawing committed costs from `budget`. The second
    /// part (`stage_environment`) needs only this region's environment and the
    /// returned forcing, so a planet may run the environments of several
    /// regions at the same time; `finish_stage` completes the day. Not atomic:
    /// on error the caller discards `self`, `region`, `external` and `budget`
    /// (as the planet does with its day copy). `stage_day` is the atomic
    /// composition of the three parts.
    pub fn begin_stage(
        &mut self,
        region: &mut Region,
        economy: &Economy,
        extra_equipment_count: u64,
        external: &mut [LogisticsState],
        budget: &mut u64,
    ) -> Result<PendingStage> {
        self.prepare_stage(region, economy)?;
        self.begin_stage_prepared(region, economy, extra_equipment_count, external, budget)
    }
    /// PERF3 (1-F): independent per-region batch template refresh before the
    /// sequential shared-budget production pass. Depends only on this region's
    /// state and `region`, so a multi-region planet may refresh regions in
    /// parallel and then run `begin_stage_prepared` in region number order.
    pub fn prepare_stage(&mut self, region: &Region, economy: &Economy) -> Result<()> {
        self.check_region(region)?;
        ensure(
            economy.day() == self.day + 1,
            "regional/economy calendar mismatch",
        )?;
        self.refresh_brine_batches(region)?;
        self.refresh_salt_feeds(region)?;
        self.refresh_saltworks_batches()?;
        Ok(())
    }
    /// PERF3 (1-F): `begin_stage` after [`Self::prepare_stage`] has refreshed
    /// this region's batch templates.
    pub fn begin_stage_prepared(
        &mut self,
        region: &mut Region,
        economy: &Economy,
        extra_equipment_count: u64,
        external: &mut [LogisticsState],
        budget: &mut u64,
    ) -> Result<PendingStage> {
        self.begin_stage_prepared_in(
            crate::LedgerRegion::HOME.region,
            region,
            economy,
            extra_equipment_count,
            external,
            budget,
        )
    }
    /// `begin_stage_prepared` of planet region `number`, whose city's
    /// merchant chemical market the works buy from (ECON2b-1).
    #[allow(clippy::too_many_arguments)] // begin_stage's inputs plus the region number.
    pub fn begin_stage_prepared_in(
        &mut self,
        number: u32,
        region: &mut Region,
        economy: &Economy,
        extra_equipment_count: u64,
        external: &mut [LogisticsState],
        budget: &mut u64,
    ) -> Result<PendingStage> {
        let market = economy.merchant_day_book(number);
        // ECON4d: the day's prices of the later wares follow the basic chemicals'.
        self.basic_index = economy.basic_price_index(number);
        self.advance_physical(
            region,
            economy,
            extra_equipment_count,
            external,
            budget,
            market,
        )
    }
    /// W4: the environment of the staged day (see `begin_stage`).
    pub fn stage_environment(&mut self, pending: &mut PendingStage) -> Result<()> {
        let forcing = pending
            .forcing
            .take()
            .ok_or_else(|| error("environment already staged"))?;
        let day = forcing.day;
        pending.environment = Some(self.environment.advance_day_in_place(forcing)?);
        self.environment
            .receive_radon(day, std::mem::take(&mut pending.radon))?;
        Ok(())
    }
    /// W4: the last part of the staged day (see `begin_stage`): projection,
    /// crews and the integrated daily audit.
    pub fn finish_stage(
        &mut self,
        region: &mut Region,
        pending: PendingStage,
    ) -> Result<StagedDay> {
        let staged = self.finish_physical(region, pending)?;
        self.validate_daily(region)?;
        Ok(staged)
    }
    /// Book staged regional days in one economy day: wages for every staged
    /// crew are paid only if all committed charges plus wages fit the funds
    /// (M14 rule, now across regions), then each region's charges are posted
    /// in the given order with its planet region attribution.
    pub fn book_days(
        economy: &mut Economy,
        staged: &[(crate::LedgerRegion, &StagedDay)],
    ) -> Result<crate::DayReport> {
        let paid_people = staged.iter().try_fold(0u64, |n, (_, s)| {
            n.checked_add(s.paid_people)
                .ok_or_else(|| error("crew count overflow"))
        })?;
        // Expenses are booked in the new day's account after all physical stages.
        // Reserve committed material costs before deciding whether labor is paid.
        let labor = economy.labor_quote(paid_people)?;
        let charge_sum = staged
            .iter()
            .flat_map(|(_, s)| &s.charges)
            .try_fold(0u64, |sum, (_, v, _)| {
                sum.checked_add(*v).ok_or_else(|| error("expense overflow"))
            })?;
        let labor_people = if charge_sum.saturating_add(labor) <= economy.funds() {
            paid_people
        } else {
            0
        };
        // ECON2b-1: the works' purchases join today's merchant markets, which
        // the day update closes.
        for (region, day) in staged {
            for (&chemical, &micrograms) in &day.merchant_purchases {
                economy.record_merchant_purchase(region.region, chemical, micrograms)?;
            }
        }
        // Regional crew totals and the host's existing LAB equipment charge
        // share the wage API; only regional trains change staffing semantics.
        let mut account_report = economy.advance_day_reserving(labor_people, charge_sum)?;
        for (region, day) in staged {
            for (category, amount, description) in &day.charges {
                if *amount > 0 {
                    economy.expense_in(*category, *amount, description, *region)?;
                }
            }
        }
        account_report.total_funds = economy.funds();
        Ok(account_report)
    }
    fn advance_physical(
        &mut self,
        region: &mut Region,
        economy: &Economy,
        extra: u64,
        external: &mut [LogisticsState],
        budget: &mut u64,
        mut market: Option<MerchantBook>,
    ) -> Result<PendingStage> {
        let mut merchant_purchases = BTreeMap::new();
        // Fixed order: world -> production -> M11 -> M13 (economy booked later).
        region.advance_day()?;
        let next_day = self.day + 1;
        let mut emissions = Vec::new();
        let mut charges = Vec::new();
        let mut produced = Vec::new();
        let mut days = BTreeMap::new();
        let costs = bundled_costs()?;
        let labor_rate = economy.labor_quote(1)?;
        let mut funds = *budget;
        // OPS1: every factory's upkeep comes first, whatever its state. On a
        // day the silver does not cover it, only what is left is paid (the
        // rest is not carried over).
        let operation = OperationSettings::bundled()?;
        let mut upkeep = 0u64;
        for factory in self.factories.values_mut() {
            // SALT1b-2: a saltworks also keeps its ponds' floor.
            let day = if factory.saltworks.is_some() {
                factory.upkeep_silver_per_day()?
            } else {
                let extra = factory
                    .hcl_absorber
                    .as_ref()
                    .map_or(0, |a| a.construction_silver);
                operation.factory_upkeep_per_day(
                    factory.method,
                    factory.process()?.construction_silver.saturating_add(extra),
                )
            };
            upkeep = upkeep
                .checked_add(day)
                .ok_or_else(|| error("upkeep overflow"))?;
        }
        // T1: built lines pay their upkeep on the same line of the ledger.
        upkeep = upkeep
            .checked_add(self.line_upkeep(operation)?)
            .ok_or_else(|| error("upkeep overflow"))?;
        // MINE1: mines pay their upkeep on the same line.
        upkeep = upkeep
            .checked_add(self.mine_upkeep()?)
            .ok_or_else(|| error("upkeep overflow"))?;
        // MET1d-1: the works pay their upkeep on the same line.
        upkeep = upkeep
            .checked_add(self.works_upkeep()?)
            .ok_or_else(|| error("upkeep overflow"))?;
        // PET1b: oil wells and pits likewise.
        upkeep = upkeep
            .checked_add(self.petroleum_upkeep()?)
            .ok_or_else(|| error("upkeep overflow"))?;
        let upkeep = upkeep.min(funds);
        if upkeep > 0 {
            funds -= upkeep;
            charges.push((
                LedgerCategory::Upkeep,
                upkeep,
                crate::saved::LEDGER_UPKEEP.into(),
            ));
        }
        // T1b: today's map, and the links freight cannot take today (land
        // links under today's water, saved links kept for lots on their way).
        let closed = self.refresh_public(region)?;
        let mut crews = 0u64;
        // MET2b-3: the copper smelters run first, so that the gas they send is
        // in the lead chambers' feeds the same day.
        self.run_works(
            region,
            next_day,
            labor_rate,
            &mut funds,
            &mut charges,
            &mut emissions,
            &mut crews,
            works::WorksPhase::GasSources,
        )?;
        for id in self.factories.keys().copied().collect::<Vec<_>>() {
            let mut factory = self.factories.remove(&id).expect("factory id");
            if !factory.enabled {
                factory.status = FactoryStatus::Stopped;
                if let Some(abs) = factory.hcl_absorber.as_mut() {
                    abs.last_recovered_kg_per_day = 0.0;
                    abs.last_hcl_mass_fraction = 0.0;
                    abs.last_emitted_hcl_kg_per_day = 0.0;
                    abs.last_recovery_fraction = 0.0;
                }
                days.insert(
                    id,
                    FactoryDay {
                        status: FactoryStatus::Stopped,
                        idle: Some(IdleReason::Disabled),
                        feeds: Vec::new(),
                        wages_paid: false,
                    },
                );
                self.factories.insert(id, factory);
                continue;
            }
            if factory.damaged.is_some() {
                factory.status = FactoryStatus::Stopped;
                days.insert(
                    id,
                    FactoryDay {
                        status: FactoryStatus::Stopped,
                        idle: Some(IdleReason::Damaged),
                        feeds: Vec::new(),
                        wages_paid: false,
                    },
                );
                self.factories.insert(id, factory);
                continue;
            }
            // OPS1: a resumed factory's crew is reassembled until its ready day.
            let reassembling = factory.crew_ready_day.is_some_and(|d| next_day < d);
            if !reassembling {
                factory.crew_ready_day = None;
            }
            let ready_ports: Vec<bool> = factory
                .feeds
                .iter()
                .map(|f| contains(&f.stock, &f.daily_stock))
                .collect();
            let absorber_water = if factory.method == FactoryMethod::Sulfate
                && let Some(abs) = factory.hcl_absorber.as_ref()
                && abs.water_per_kg_nacl > 0.0
            {
                let nacl = Chemical::new("NaCl", Phase::Solid)?;
                let nacl_kg = factory
                    .feeds
                    .iter()
                    .find(|fd| fd.material == Material::Salt)
                    .map_or(Ok(0.0), |fd| -> Result<f64> {
                        let k = fd.daily_stock.entries().get(&nacl).map_or(0, |m| m.0) as f64 / 1e9;
                        if k > 0.0 {
                            Ok(k)
                        } else {
                            Ok(mass(&fd.daily_stock)? as f64 / 1e9)
                        }
                    })?;
                let need_liters = (abs.water_per_kg_nacl * nacl_kg).round() as u64;
                if need_liters > 0 {
                    let intake_info = factory
                        .feeds
                        .iter()
                        .find(|f| f.material == Material::Water)
                        .map(|f| {
                            let pos = self.logistics.network().nodes()[&f.source.node].position;
                            let water_node = match f.source.origin {
                                Origin::Lake(_) => self.environment.lake_node(),
                                _ => self
                                    .environment
                                    .world_grid()
                                    .and_then(|g| g.water_node_at(pos)),
                            };
                            (pos, water_node)
                        });
                    match intake_info {
                        Some((pos, Some(water_node)))
                            if !self.intake_salted(region, pos, operation)?
                                && preview_water(&self.environment, water_node, need_liters)
                                    .is_ok() =>
                        {
                            Some((true, Some((water_node, need_liters, nacl_kg))))
                        }
                        _ => Some((false, None)),
                    }
                } else {
                    Some((true, None))
                }
            } else {
                None
            };
            let absorber_ready = absorber_water.is_none_or(|(ok, _)| ok);
            let ready = ready_ports.iter().all(|r| *r) && absorber_ready;
            let mut hcl_absorber_plan = if factory.method == FactoryMethod::Sulfate
                && !reassembling
                && ready
                && let Some(gas_stock) = factory.outputs.get("hcl-emission")
                && let Some(mut abs_next) = factory.hcl_absorber.clone()
            {
                let (extract, h2o_ug, daily_nacl_kg) =
                    if let Some((_, Some((water_node, liters, nacl_kg)))) = absorber_water {
                        let preview = preview_water(&self.environment, water_node, liters)?;
                        let (h2o_ug, _) = split_water_bystanders(&preview)?;
                        (Some((water_node, liters)), h2o_ug, nacl_kg)
                    } else {
                        (None, 0, 0.0)
                    };
                let res = absorb_leblanc_hcl(gas_stock, h2o_ug, daily_nacl_kg, &mut abs_next)?;
                Some((extract, abs_next, res))
            } else {
                None
            };
            let mut operating = operation_charges_for(
                &factory,
                costs,
                hcl_absorber_plan.as_ref().map(|(_, _, res)| &res.residual),
            )?;
            let process = factory.process()?;
            let heat = charge_value(process.heat_gj_per_day * costs.external_heat_per_gj)?;
            if heat > 0 {
                operating.push((
                    LedgerCategory::FuelAndRawMaterial,
                    heat,
                    crate::saved::method(factory.method).into(),
                ));
            }
            // CH1b: the water that came with own acid (weaker than the pure
            // acid a port takes) is boiled off at the works today, its heat
            // bought as external heat; other species of the acid are solid
            // waste. Only on a production day. SALT1b-3: a salt port's design
            // takes its salt's impurities and water (they react in the
            // process), so only a species the design does not hold is
            // treated this way (until the next re-solve).
            let surpluses = [
                (
                    feed_surplus(&factory, Material::SulfuricAcid)?,
                    "acid-water",
                    "acid-residue",
                ),
                (
                    feed_surplus(&factory, Material::Salt)?,
                    "salt-water",
                    "salt-residue",
                ),
            ];
            for (surplus, _, _) in &surpluses {
                let surplus_heat = charge_value(
                    mass(&surplus.water)? as f64 / 1e9
                        * WATER_VAPORIZATION_GJ_PER_KG
                        * costs.external_heat_per_gj,
                )?;
                if surplus_heat > 0 {
                    operating.push((
                        LedgerCategory::FuelAndRawMaterial,
                        surplus_heat,
                        crate::saved::method(factory.method).into(),
                    ));
                }
                let surplus_disposal =
                    charge_value(mass(&surplus.other)? as f64 / 1e9 * costs.solid_waste_per_kg)?;
                if surplus_disposal > 0 {
                    operating.push((
                        LedgerCategory::Disposal,
                        surplus_disposal,
                        crate::saved::LEDGER_DISPOSAL.into(),
                    ));
                }
            }
            // HP1e-2: a lead chamber on ammonia needs its day's ammonia
            // from the warehouse (and pays its road freight and burner).
            let chamber_draw = if factory.ammonia_nox && !reassembling && ready {
                self.plan_chamber_ammonia(region, &process.external_inputs, factory.position)?
            } else {
                None
            };
            let ammonia_short =
                factory.ammonia_nox && !reassembling && ready && chamber_draw.is_none();
            if let Some(draw) = &chamber_draw {
                for (category, silver, label) in [
                    (
                        LedgerCategory::Transport,
                        draw.transport,
                        crate::saved::LEDGER_TRANSPORT,
                    ),
                    (
                        LedgerCategory::Upkeep,
                        draw.burner,
                        crate::saved::LEDGER_UPKEEP,
                    ),
                ] {
                    if silver > 0 {
                        operating.push((category, silver, label.into()));
                    }
                }
            }
            let running_cost = operating.iter().map(|(_, v, _)| *v).sum::<u64>();
            let factory_labor = factory
                .crew_count
                .checked_mul(labor_rate)
                .ok_or_else(|| error("labor overflow"))?;
            let wages_paid;
            let idle;
            if !reassembling
                && ready
                && !ammonia_short
                && running_cost.saturating_add(factory_labor) <= funds
            {
                for feed in &mut factory.feeds {
                    subtract(&mut feed.stock, &feed.daily_stock)?;
                }
                for (surplus, water_port, residue_port) in &surpluses {
                    for (index, part) in &surplus.ports {
                        subtract(&mut factory.feeds[*index].stock, part)?;
                    }
                    if mass(&surplus.water)? > 0 {
                        let vapour = Stock::new(
                            surplus
                                .water
                                .items_slice()
                                .iter()
                                .map(|(_, m)| Ok((Chemical::new("H2O", Phase::Gas)?, *m)))
                                .collect::<Result<Vec<_>>>()?,
                        )?;
                        emissions.push(self.emission(&factory, water_port, vapour, next_day)?);
                    }
                    if mass(&surplus.other)? > 0 {
                        emissions.push(self.emission(
                            &factory,
                            residue_port,
                            surplus.other.clone(),
                            next_day,
                        )?);
                    }
                }
                merge(&mut self.external_inputs, &process.external_inputs)?;
                if let Some(draw) = &chamber_draw {
                    self.take_chamber_ammonia(&factory, draw, next_day, &mut emissions)?;
                }
                if let Some((extract, abs_next, _)) = hcl_absorber_plan.as_ref() {
                    if let Some((water_node, liters)) = extract {
                        let water_stock = self.environment.extract_water(*water_node, *liters)?;
                        merge(&mut self.internal_water, &water_stock)?;
                        let (_, bystander) = split_water_bystanders(&water_stock)?;
                        if let Some(bystander) = bystander {
                            emissions.push(chemifacta_environment::Emission {
                                day: next_day,
                                facility_id: factory.id,
                                port: "hcl-absorber-blowdown".into(),
                                position: chemifacta_environment::Point {
                                    x_m: i64::from(factory.position.x_m),
                                    z_m: i64::from(factory.position.z_m),
                                },
                                release: chemifacta_environment::Release::Water(*water_node),
                                stock: bystander,
                            });
                        }
                    }
                    factory.hcl_absorber = Some(abs_next.clone());
                }
                let absorber_res = hcl_absorber_plan.take().map(|(_, _, res)| res);
                let mut outgoing = Stock::default();
                let product_port = factory.product().port();
                let factory_pos = factory.position;
                let outputs = factory.outputs.clone();
                let keep_cinder = factory.keep_cinder;
                for (port, stock) in &outputs {
                    merge(&mut outgoing, stock)?;
                    if port == product_port {
                        merge(self.warehouse.entry(id).or_default(), stock)?;
                    } else if port == "hcl-emission"
                        && let Some(res) = absorber_res.as_ref()
                    {
                        if let Some((rec_stock, rec_lot)) = res.recovered.as_ref() {
                            merge(&mut self.lots_issued, rec_stock)?;
                            self.works_account.inputs.add_lot(rec_lot)?;
                            self.store_add_at(
                                works::HYDROCHLORIC_ACID,
                                rec_lot.clone(),
                                Some(factory_pos),
                            )?;
                        }
                        self.process_rounding_ug = self
                            .process_rounding_ug
                            .checked_add(res.rounding_ug)
                            .ok_or_else(|| error("rounding overflow"))?;
                        if mass(&res.residual)? > 0 {
                            emissions.push(self.emission(
                                &factory,
                                port,
                                res.residual.clone(),
                                next_day,
                            )?);
                        }
                    } else if port == "hydrochloric-acid" {
                        merge(&mut factory.byproducts, stock)?;
                    } else if keep_cinder && port == chemifacta_industry::lead_chamber::RESIDUE_PORT
                    {
                        let (cinder, rest) = split_cinder(stock)?;
                        if mass(&cinder)? > 0 {
                            let depot = self.depot.entry(CINDER_CARGO.into()).or_default();
                            merge(depot, &cinder)?;
                        }
                        if mass(&rest)? > 0 {
                            emissions.push(self.emission(&factory, port, rest, next_day)?);
                        }
                    } else {
                        emissions.push(self.emission(&factory, port, stock.clone(), next_day)?);
                    }
                }
                let delta = i128::try_from(mass(&outgoing)?).map_err(error)?
                    - i128::try_from(mass(&process.incoming)?).map_err(error)?;
                ensure(
                    (delta as f64 - process.expected_mass_residual_ug).abs()
                        <= process.boundary_quantization_bound_ug,
                    "process mass residual differs from solver residual/boundary quantization",
                )?;
                self.process_rounding_ug = self
                    .process_rounding_ug
                    .checked_add(delta)
                    .ok_or_else(|| error("rounding overflow"))?;
                funds -= running_cost + factory_labor;
                charges.extend(operating);
                factory.produced_days += 1;
                factory.status = FactoryStatus::Running;
                factory.waiting_days = 0;
                produced.push(id);
                wages_paid = true;
                idle = None;
            } else {
                // OPS1: a crew waiting for feeds or being reassembled draws
                // its wages when the silver covers them. A factory whose feeds
                // are ready but whose running costs and wages are not covered
                // stops without wages (M14), as does an unpaid waiting crew.
                wages_paid = (reassembling || !ready || ammonia_short) && factory_labor <= funds;
                if wages_paid {
                    funds -= factory_labor;
                    factory.status = FactoryStatus::Waiting;
                    idle = Some(if reassembling {
                        IdleReason::Reassembling
                    } else if ammonia_short {
                        IdleReason::WarehouseAmmonia
                    } else {
                        IdleReason::Feeds
                    });
                } else {
                    factory.status = FactoryStatus::Stopped;
                    idle = Some(IdleReason::Funds);
                }
                factory.waiting_days += 1;
                if let Some(abs) = factory.hcl_absorber.as_mut() {
                    abs.last_recovered_kg_per_day = 0.0;
                    abs.last_hcl_mass_fraction = 0.0;
                    abs.last_emitted_hcl_kg_per_day = 0.0;
                    abs.last_recovery_fraction = 0.0;
                }
            }
            if wages_paid {
                crews = crews
                    .checked_add(factory.crew_count)
                    .ok_or_else(|| error("crew count overflow"))?;
            }
            let mut feed_days: Vec<FeedDay> = Vec::with_capacity(factory.feeds.len());
            // Replenish one full lot per port. Freight stays physically owned in
            // transit until arrival; factories cannot use tomorrow's delivery.
            for (index, &port_ready) in ready_ports.iter().enumerate() {
                // One EXTRA daily lot can fill the approved operating reserve;
                // every order retains its own real freight/cost/arrival.
                for _ in 0..(1 + usize::from(factory.brine_purification.is_some())) {
                    let feed = factory.feeds[index].clone();
                    let mut outcome = |replenishment, acid_supply| {
                        if let Some(previous) = feed_days.iter_mut().find(|d| d.port == feed.port) {
                            if previous.replenishment != Replenishment::Procured {
                                previous.replenishment = replenishment;
                                previous.acid_supply = acid_supply;
                            }
                        } else {
                            feed_days.push(FeedDay {
                                port: feed.port.clone(),
                                material: feed.material,
                                ready: port_ready,
                                replenishment,
                                arrival_day: None,
                                acid_supply,
                                bypassed: Vec::new(),
                            });
                        }
                    };
                    // MET2b-3: a gas-fed chamber's sulfur is the smelter's gas; none
                    // is ordered.
                    if factory.gas_fed && feed.material == Material::Sulfur {
                        outcome(Replenishment::NotNeeded, None);
                        continue;
                    }
                    // T1: a lot that takes k days on the road is used k days after
                    // it is ordered, so the port keeps k lots in stock or on their
                    // way (one per day until it arrives) and the plant runs every
                    // day. k is the trip of the newest lot on its way, else of the
                    // feed's planned route. k = 1 is the rule before T1: order
                    // when the port holds no full lot and none is on its way.
                    let on_way: Vec<u64> = self
                        .transit
                        .iter()
                        .filter(|(_, t)| t.factory == id && t.port == feed.port)
                        .map(|(&s, _)| s)
                        .collect();
                    let lead = on_way
                        .last()
                        .and_then(|s| self.logistics.shipments().get(s))
                        .map_or_else(
                            || feed.route.duration_seconds.div_ceil(86_400),
                            |s| s.arrival_day - s.departure_day,
                        )
                        .max(1);
                    // PROC5 [provisional]: one additional operating day protects
                    // the reagent/water plans against true brine composition drift.
                    // Order size remains one daily lot; booked freight is untouched.
                    let stock_days = lead + u64::from(factory.brine_purification.is_some());
                    let stocked = lots_held(&feed.stock, &feed.daily_stock, stock_days)?;
                    if stocked >= stock_days {
                        outcome(Replenishment::NotNeeded, None);
                        continue;
                    }
                    if stocked + on_way.len() as u64 >= stock_days {
                        outcome(Replenishment::InTransit, None);
                        continue;
                    }
                    // MINE1: every other feed (but water and brine, taken at
                    // their source) takes the regional warehouse's stock first:
                    // the warehouse -> the deposit or merchant it was built with.
                    if depot_feed(feed.material) {
                        match self.procure_from_depot(region, &factory, index, funds, &closed)? {
                            DepotLot::Procured {
                                transport,
                                same_site,
                            } => {
                                outcome(Replenishment::Procured, None);
                                funds -= transport;
                                if transport > 0 {
                                    charges.push((
                                        LedgerCategory::Transport,
                                        transport,
                                        crate::saved::LEDGER_TRANSPORT.into(),
                                    ));
                                }
                                if let Some(lot) = same_site {
                                    factory.deliver(index, &lot)?;
                                }
                                continue;
                            }
                            DepotLot::Funds => {
                                outcome(Replenishment::Funds, None);
                                continue;
                            }
                            DepotLot::NotAvailable => {}
                        }
                    }
                    // SALT1b-2: a salt port takes own salt first (the region's
                    // saltworks' warehouses, then salt from other regions).
                    if feed.material == Material::Salt {
                        match self.procure_own_salt(region, &factory, index, funds, &closed)? {
                            salt::OwnSalt::Procured {
                                transport,
                                same_site,
                            } => {
                                outcome(Replenishment::Procured, None);
                                funds -= transport;
                                if transport > 0 {
                                    charges.push((
                                        LedgerCategory::Transport,
                                        transport,
                                        crate::saved::LEDGER_TRANSPORT.into(),
                                    ));
                                }
                                if let Some(lot) = same_site {
                                    factory.deliver(index, &lot)?;
                                }
                                continue;
                            }
                            salt::OwnSalt::Funds => {
                                outcome(Replenishment::Funds, None);
                                continue;
                            }
                            salt::OwnSalt::NotAvailable => {}
                        }
                    }
                    // CH1b: an acid port takes own acid first (the region's
                    // lead-chamber warehouses, then acid from other regions).
                    if feed.material == Material::SulfuricAcid {
                        match self.procure_own_acid(&factory, index, funds, &closed)? {
                            OwnAcid::Procured {
                                transport,
                                same_site,
                                source,
                            } => {
                                outcome(Replenishment::Procured, Some(source));
                                funds -= transport;
                                if transport > 0 {
                                    charges.push((
                                        LedgerCategory::Transport,
                                        transport,
                                        crate::saved::LEDGER_TRANSPORT.into(),
                                    ));
                                }
                                if let Some(lot) = same_site {
                                    factory.deliver(index, &lot)?;
                                }
                                continue;
                            }
                            OwnAcid::Funds(source) => {
                                outcome(Replenishment::Funds, Some(source));
                                continue;
                            }
                            OwnAcid::NotAvailable => {}
                        }
                    }
                    // HP1d: an ammonia works' makeup takes the region's
                    // liquid ammonia first, the merchant the rest.
                    let mut rest_order: Option<Factory> = None;
                    if feed.material == Material::Ammonia {
                        match self.procure_own_ammonia(
                            region,
                            &factory,
                            index,
                            funds,
                            next_day,
                            &mut emissions,
                        )? {
                            works::OwnAmmonia::NotAvailable => {}
                            works::OwnAmmonia::Funds => {
                                outcome(Replenishment::Funds, None);
                                continue;
                            }
                            works::OwnAmmonia::Taken {
                                lot,
                                micrograms,
                                transport,
                                rest,
                            } => {
                                funds -= transport;
                                if transport > 0 {
                                    charges.push((
                                        LedgerCategory::Transport,
                                        transport,
                                        crate::saved::LEDGER_TRANSPORT.into(),
                                    ));
                                }
                                factory.deliver(index, &lot)?;
                                works::AmmoniaMakeup::add(
                                    &mut factory.ammonia_makeup,
                                    next_day,
                                    micrograms,
                                    0,
                                )?;
                                let Some(rest) = rest else {
                                    outcome(Replenishment::Procured, None);
                                    continue;
                                };
                                let mut part = factory.clone();
                                part.feeds[index].daily_stock = rest;
                                rest_order = Some(part);
                            }
                        }
                    }
                    let merchant_acid =
                        (feed.material == Material::SulfuricAcid).then_some(AcidSupply::Merchant);
                    // T1c: lake and sea water feeds are taken at today's
                    // water's edge.
                    let from = self.shore_feed_start(
                        region,
                        self.logistics.network(),
                        factory.site,
                        &feed,
                        &closed,
                    )?;
                    let order = rest_order.as_ref().unwrap_or(&factory);
                    let makeup_kg = (feed.material == Material::Ammonia)
                        .then(|| order.feeds[index].daily_stock.total())
                        .transpose()?;
                    match self.procure(
                        region,
                        order,
                        index,
                        from,
                        next_day,
                        &mut emissions,
                        funds,
                        &closed,
                        market.as_ref(),
                    ) {
                        Ok(Some(Procurement {
                            cost,
                            transport,
                            disposal,
                            same_site,
                            bypassed,
                            chemical,
                        })) => {
                            // ECON2b-1: the lot leaves the day's market, and
                            // the factory keeps what it paid.
                            if let Some(purchase) = chemical
                                && let Some(book) = market.as_mut()
                            {
                                book.buy(purchase.chemical, purchase.micrograms as f64 / 1e9)
                                    .map_err(error)?;
                                let total: &mut u64 =
                                    merchant_purchases.entry(purchase.chemical).or_default();
                                *total = total
                                    .checked_add(purchase.micrograms)
                                    .ok_or_else(|| error("purchase overflow"))?;
                                factory.record_purchase(next_day, purchase)?;
                            }
                            if let Some(bought) = makeup_kg
                                && factory.ammonia_makeup.is_some()
                            {
                                works::AmmoniaMakeup::add(
                                    &mut factory.ammonia_makeup,
                                    next_day,
                                    0,
                                    u64::try_from(bought.0).map_err(error)?,
                                )?;
                            }
                            outcome(Replenishment::Procured, merchant_acid);
                            if let Some(d) = feed_days.iter_mut().find(|d| d.port == feed.port) {
                                for (c, m) in bypassed.items_slice() {
                                    d.bypassed.push((c.formula().to_owned(), m.0));
                                }
                            }
                            funds -= cost + transport + disposal;
                            if cost > 0 {
                                charges.push((
                                    LedgerCategory::FuelAndRawMaterial,
                                    cost,
                                    crate::saved::material(feed.material).into(),
                                ));
                            }
                            if transport > 0 {
                                charges.push((
                                    LedgerCategory::Transport,
                                    transport,
                                    crate::saved::LEDGER_TRANSPORT.into(),
                                ));
                            }
                            if disposal > 0 {
                                charges.push((
                                    LedgerCategory::Disposal,
                                    disposal,
                                    crate::saved::LEDGER_DISPOSAL.into(),
                                ));
                            }
                            // Same-node deliveries arrive after production today.
                            if let Some(lot) = same_site {
                                factory.deliver(index, &lot)?;
                            }
                        }
                        Ok(None) => outcome(Replenishment::Funds, merchant_acid),
                        Err(e) => {
                            let cause = match &e {
                                RegionalError::Unavailable(_) => RefusalCause::Unavailable,
                                RegionalError::World(
                                    chemifacta_world::WorldError::Insufficient,
                                ) => RefusalCause::DepositInsufficient,
                                RegionalError::Logistics(
                                    chemifacta_logistics::LogisticsError::Capacity,
                                ) => RefusalCause::FreightCapacity,
                                RegionalError::Logistics(
                                    chemifacta_logistics::LogisticsError::NoRoute,
                                ) => RefusalCause::NoRoute,
                                RegionalError::Environment(_) => RefusalCause::Environment,
                                RegionalError::IntakeSalted => RefusalCause::IntakeSalted,
                                RegionalError::Economy(EconomyError::MerchantOutsideCap {
                                    ..
                                }) => RefusalCause::OutsideCap,
                                _ => return Err(e),
                            };
                            outcome(
                                Replenishment::Refused {
                                    cause,
                                    detail: e.to_string(),
                                },
                                merchant_acid,
                            );
                        }
                    }
                }
            }
            days.insert(
                id,
                FactoryDay {
                    status: factory.status,
                    idle,
                    feeds: feed_days,
                    wages_paid,
                },
            );
            self.factories.insert(id, factory);
        }
        // ACID2e: buy ordered commercial explosives into magazines before mines blast.
        self.buy_explosives(&mut funds, &mut charges)?;
        // MINE1: the mines dig after the factories ordered their lots.
        let mine_days = self.run_mines(
            region,
            next_day,
            labor_rate,
            &mut funds,
            &mut charges,
            &mut emissions,
            &mut crews,
            &closed,
        )?;
        // MET1d-1: the works after the mines (camps, kilns, ovens).
        self.run_works(
            region,
            next_day,
            labor_rate,
            &mut funds,
            &mut charges,
            &mut emissions,
            &mut crews,
            works::WorksPhase::Rest,
        )?;
        // PET1b: then the rigs, oil wells and pits.
        self.run_petroleum(
            region,
            next_day,
            labor_rate,
            &mut funds,
            &mut charges,
            &mut emissions,
            &mut crews,
        )?;
        // ACID2e: daily deterministic accident rolls after production.
        let mut incidents = self.run_accidents(
            region,
            next_day,
            &mine_days,
            &mut funds,
            &mut charges,
            &mut emissions,
        )?;
        // ENV2: the leaks of the chlorosilane and fluoride works.
        incidents.extend(self.run_leak_accidents(
            region,
            next_day,
            &mut funds,
            &mut charges,
            &mut emissions,
        )?);
        // T1 display: the freight entering each link today, before today's
        // arrivals leave the books.
        let link_flows = self.logistics.link_flows(self.logistics.day())?;
        let pending = self.logistics.shipments().clone();
        let arrivals = self.logistics.advance_day()?;
        for id in &arrivals {
            if self.mine_transit.contains_key(id) {
                self.arrive_mine_lot(*id, &pending[id], next_day, &mut emissions)?;
                continue;
            }
            let transit = self
                .transit
                .remove(id)
                .ok_or_else(|| error("arrival has no physical lot"))?;
            let shipment = &pending[id];
            let request = &shipment.quote.request;
            let lost = portion(
                &transit.stock,
                u128::from(shipment.quote.handling_residue_grams),
                u128::from(request.amount.0),
            )?;
            let mut delivered = transit.stock;
            subtract(&mut delivered, &lost)?;
            self.logistics.withdraw(
                request.to,
                &request.cargo,
                FreightGrams(request.amount.0 - shipment.quote.handling_residue_grams),
            )?;
            let factory = &self.factories[&transit.factory];
            if mass(&lost)? > 0 {
                emissions.push(self.emission(
                    factory,
                    &format!("handling:{id}"),
                    lost,
                    next_day,
                )?);
            }
            let factory = self
                .factories
                .get_mut(&transit.factory)
                .expect("destination");
            let index = factory
                .feeds
                .iter()
                .position(|f| f.port == transit.port)
                .ok_or_else(|| error("arrival port"))?;
            factory.deliver(index, &delivered)?;
        }
        // OPS1: when the lots still on their way after today's arrivals arrive.
        for (id, day) in &mut days {
            for feed in &mut day.feeds {
                feed.arrival_day = self
                    .transit
                    .iter()
                    .find(|(_, t)| t.factory == *id && t.port == feed.port)
                    .and_then(|(shipment, _)| self.logistics.shipments().get(shipment))
                    .map(|s| s.arrival_day);
            }
        }
        for freight in external {
            ensure(freight.day() == self.day, "host freight calendar mismatch")?;
            freight.advance_day()?;
        }
        let coastal = region.truth().terrain().sea_level_mm().is_some();
        if let Some(inflow) = self.ocean_inflow(coastal, next_day, &emissions)? {
            merge(&mut self.ocean_inputs, &inflow.stock)?;
            emissions.push(inflow);
        }
        let rain = f64::from(region.truth().climate().annual_precipitation_mm) / 365.0;
        *budget = funds;
        Ok(PendingStage {
            day: next_day,
            extra,
            forcing: Some(DayForcing {
                day: next_day,
                emissions,
                rain_mm_day: rain,
                withdrawals_liters: BTreeMap::new(),
            }),
            environment: None,
            produced,
            arrived_shipments: arrivals,
            charges,
            factories: days,
            crews,
            link_flows,
            merchant_purchases,
            incidents,
            radon: std::mem::take(&mut self.radon_today),
            camp_moves: std::mem::take(&mut self.camp_moves_today),
        })
    }
    fn finish_physical(&mut self, region: &mut Region, pending: PendingStage) -> Result<StagedDay> {
        let environment = pending
            .environment
            .ok_or_else(|| error("environment not staged"))?;
        self.day = pending.day;
        self.sync_projection(region)?;
        self.day_flows = transport::DayFlows(pending.link_flows.clone());
        // OPS1: running, waiting and reassembling crews whose wages today's
        // budget holds (M14 paid running crews only).
        let paid_people = pending
            .extra
            .checked_add(pending.crews)
            .ok_or_else(|| error("crew count overflow"))?;
        Ok(StagedDay {
            day: pending.day,
            produced: pending.produced,
            arrived_shipments: pending.arrived_shipments,
            environment,
            charges: pending.charges,
            paid_people,
            factories: pending.factories,
            link_flows: pending.link_flows,
            merchant_purchases: pending.merchant_purchases,
            incidents: pending.incidents,
            camp_moves: pending.camp_moves,
        })
    }
    /// Open-ocean boundary of a coastal region (W1): standard seawater that
    /// returns the sea exactly to its sea-level capacity at the end of today,
    /// given today's exact rain/evaporation slices and the water arriving from
    /// every reach and from today's water releases (BAL3: what the M13
    /// update routes into the sea, after the reaches restore their holdups).
    /// The sea is net evaporative by generation rule, so this is never
    /// negative and the sea never overflows.
    /// M13 has no boundary-inflow API; the parcel enters as a release into the
    /// sea node and is booked here as an ocean input, not as an emission.
    fn ocean_inflow(
        &self,
        coastal: bool,
        day: u64,
        emissions: &[Emission],
    ) -> Result<Option<Emission>> {
        if !coastal {
            return Ok(None);
        }
        let Some(node) = self.environment.lake_node() else {
            return Ok(None);
        };
        let sea_kind = self
            .environment
            .water_node_kind(node)
            .ok_or_else(|| error("missing environmental lake"))?
            .clone();
        let sea_pos = self
            .environment
            .water_node_position(node)
            .ok_or_else(|| error("missing environmental lake"))?;
        let sea_water = self
            .environment
            .water_node_stock(node)
            .ok_or_else(|| error("missing environmental lake"))?
            .water_mass()
            .0;
        let chemifacta_environment::WaterKind::Lake {
            area_m2,
            annual_rain_mm,
            annual_evaporation_mm,
            capacity_liters,
        } = sea_kind
        else {
            return Ok(None);
        };
        let slice = |annual: u128| -> Result<u128> {
            let phase = u128::from((day - 1) % 365);
            Ok(annual
                .checked_mul(phase + 1)
                .ok_or_else(|| error("ocean slice overflow"))?
                / 365
                - annual
                    .checked_mul(phase)
                    .ok_or_else(|| error("ocean slice overflow"))?
                    / 365)
        };
        let annual_water = |mm: u32| u128::from(area_m2) * u128::from(mm) * 1_000_000_000;
        let rain = slice(annual_water(annual_rain_mm))?;
        let evaporation = slice(annual_water(annual_evaporation_mm))?;
        // BAL3: the water today's update routes into the sea, after every
        // reach has restored the holdup that withdrawals lowered.
        let arriving = self.environment.arriving_water(node, day, emissions)?.0;
        let capacity = u128::from(capacity_liters) * 1_000_000_000;
        let end = checked(checked(sea_water, arriving)?, rain)?;
        let end = end.saturating_sub(evaporation);
        let water = capacity.saturating_sub(end);
        if water == 0 {
            return Ok(None);
        }
        let mut entries = vec![(Chemical::new("H2O", Phase::Liquid)?, Micrograms(water))];
        for (substance, mg_per_kg) in chemifacta_world::seawater_mg_per_kg_water()? {
            entries.push((
                Chemical::new(substance.formula(), Phase::Aqueous)?,
                Micrograms(
                    water
                        .checked_mul(u128::from(mg_per_kg))
                        .ok_or_else(|| error("ocean salt overflow"))?
                        / 1_000_000,
                ),
            ));
        }
        Ok(Some(Emission {
            day,
            facility_id: 0,
            port: "ocean-boundary".into(),
            position: sea_pos,
            release: Release::Water(node),
            stock: Stock::new(entries.into_iter().filter(|(_, m)| m.0 > 0))?,
        }))
    }
    fn emission(&self, f: &Factory, port: &str, stock: Stock, day: u64) -> Result<Emission> {
        self.emission_at(f.id, f.position, port, stock, day)
    }
    fn emission_at(
        &self,
        id: u64,
        position: Position,
        port: &str,
        stock: Stock,
        day: u64,
    ) -> Result<Emission> {
        let grid = self
            .environment
            .world_grid()
            .ok_or_else(|| error("missing environmental grid"))?;
        let release = if stock.all_gas() {
            Release::Air
        } else if stock.water_mass().0 > 0 {
            Release::Water(
                grid.water_node_at(position)
                    .ok_or_else(|| error("release water node"))?,
            )
        } else {
            Release::Land(
                grid.land_cell_at(position)
                    .ok_or_else(|| error("release land cell"))?,
            )
        };
        Ok(Emission {
            day,
            facility_id: id,
            port: port.into(),
            position: Point {
                x_m: i64::from(position.x_m),
                z_m: i64::from(position.z_m),
            },
            release,
            stock,
        })
    }
    /// `from`: where today's lot leaves (the saved start, or for a lake or
    /// sea water feed the day's water's edge, `shore_feed_start`). The
    /// source terminal (what is drawn, and where its upstream residue is
    /// returned) is the saved one.
    #[allow(clippy::too_many_arguments)] // One port's inputs plus today's closed links.
    fn procure(
        &mut self,
        region: &mut Region,
        factory: &Factory,
        index: usize,
        from: NodeId,
        day: u64,
        emissions: &mut Vec<Emission>,
        funds: u64,
        closed: &std::collections::BTreeSet<chemifacta_logistics::LinkId>,
        market: Option<&MerchantBook>,
    ) -> Result<Option<Procurement>> {
        let feed = &factory.feeds[index];
        let target = &feed.daily_stock;
        let raw_brine = feed.port == "raw-brine-intake:feed";
        // SALT1b-2: a saltworks draws whole brine (water and every dissolved
        // species, nothing returned upstream).
        let whole_brine = feed.port == chemifacta_industry::saltworks::BRINE_PORT;
        // SALT1b-2 (decision 2): the city merchant's salt is its whole lot,
        // an external input. (The pure NaCl once drawn from the lake at the
        // brine salt price, region 6's ammonia intake, is gone: decision 4b.)
        let merchant_salt = feed.material == Material::Salt && feed.source.origin == Origin::Public;
        let supply_target = if merchant_salt {
            feed.merchant_lot
                .clone()
                .ok_or(RegionalError::MissingSource(Material::Salt))?
        } else {
            target.clone()
        };
        let sourcing = &supply_target;
        // Prepare on small local values. A rejected port must not copy or mutate
        // unrelated factories, environmental nodes, or the whole regional state.
        let mut water_debit = None;
        let mut ore_debit = None;
        let mut external_inputs = self.external_inputs.clone();
        let mut internal_water = self.internal_water.clone();
        let mut industrial_ore = self.industrial_ore.clone();
        // T1b.1: an intake that has lost its freeboard above the day's salt
        // lake or sea (the water rose) gives no fresh water.
        if feed.material == Material::Water
            && self.intake_salted(
                region,
                self.logistics.network().nodes()[&feed.source.node].position,
                OperationSettings::bundled()?,
            )?
        {
            return Err(RegionalError::IntakeSalted);
        }
        let mut raw = match feed.source.origin {
            Origin::Public if feed.material == Material::Water => {
                let node = self
                    .environment
                    .world_grid()
                    .and_then(|g| {
                        g.water_node_at(
                            self.logistics.network().nodes()[&feed.source.node].position,
                        )
                    })
                    .ok_or_else(|| error("mapped water intake"))?;
                let liters = u64::try_from(sourcing.water_mass().0.div_ceil(1_000_000_000))
                    .map_err(error)?;
                let stock = preview_water(&self.environment, node, liters)?;
                water_debit = Some((node, liters, None));
                merge(&mut internal_water, &stock)?;
                stock
            }
            Origin::Public => {
                merge(&mut external_inputs, sourcing)?;
                sourcing.clone()
            }
            Origin::Lake(_) => {
                let node = self
                    .environment
                    .lake_node()
                    .ok_or_else(|| error("lake source"))?;
                // SALT1b-2 (decision 4a): brine intakes draw the lake's
                // liquor at the boundary (the node itself unless it is
                // beyond the M3a boundary when fully dissolved).
                let mut view = (raw_brine || whole_brine)
                    .then(|| self.lake_brine_view(region))
                    .transpose()?;
                // A saltworks draws the water and the natural salts (a works'
                // emissions in the lake stay there) [simplification].
                if whole_brine && let Some(v) = &mut view {
                    v.liquor = salt::natural_brine(&v.liquor)?;
                }
                // The drawn lot is an exact parcel of the node unless the
                // whole node is drawn in proportion (as before SALT1b-2).
                let partitioned = whole_brine || view.as_ref().is_some_and(|v| v.crust.is_some());
                let source = match &view {
                    Some(v) => &v.liquor,
                    None => self
                        .environment
                        .water_node_stock(node)
                        .ok_or_else(|| error("lake node"))?,
                };
                if source.water_mass().0 == 0 {
                    return Err(RegionalError::Unavailable(feed.material));
                }
                let mut liters = sourcing.water_mass().0.div_ceil(1_000_000_000);
                if raw_brine {
                    // A whole source aliquot metered by total sodium, invariant
                    // to neutral-salt/ion bookkeeping and sulfate counterions.
                    let sodium = Chemical::new("Na+", Phase::Aqueous)?;
                    let available = brine::canonical_brine_stock(source)?.mass(&sodium).0;
                    ensure(available > 0, "raw brine source sodium")?;
                    liters = target
                        .mass(&sodium)
                        .0
                        .checked_mul(source.water_mass().0)
                        .ok_or_else(|| error("raw brine intake overflow"))?
                        .div_ceil(available)
                        .div_ceil(1_000_000_000);
                }
                for (c, m) in sourcing.items_slice().iter().filter(|_| !raw_brine) {
                    if c.formula() == "H2O" {
                        continue;
                    }
                    let available = source
                        .items_slice()
                        .iter()
                        .filter(|(x, _)| x.formula() == c.formula())
                        .map(|(_, m)| m.0)
                        .sum::<u128>();
                    if available == 0 {
                        return Err(RegionalError::Unavailable(feed.material));
                    }
                    let required =
                        m.0.checked_mul(source.water_mass().0)
                            .ok_or_else(|| error("lake demand overflow"))?
                            .div_ceil(available)
                            .div_ceil(1_000_000_000);
                    liters = liters.max(required);
                }
                let liters = u64::try_from(liters).map_err(error)?;
                let stock = if partitioned {
                    salt::liquor_lot(source, liters)?
                } else {
                    preview_water(&self.environment, node, liters)?
                };
                water_debit = Some((node, liters, partitioned.then(|| stock.clone())));
                merge(&mut internal_water, &stock)?;
                stock
            }
            Origin::Deposit(id) => {
                let deposit = region
                    .truth()
                    .deposits()
                    .iter()
                    .find(|d| d.id == id)
                    .ok_or_else(|| error("surveyed deposit missing"))?;
                let substance = deposit.mineral.principal_component();
                let demand = sourcing
                    .items_slice()
                    .iter()
                    .filter(|(c, _)| {
                        c.formula()
                            == Chemical::new(substance.formula(), Phase::Solid)
                                .expect("substance")
                                .formula()
                    })
                    .map(|(_, m)| m.0)
                    .sum::<u128>();
                let available = u128::from(deposit.stock.amount(substance).0) * 1_000_000;
                if available == 0 {
                    return Err(RegionalError::Unavailable(feed.material));
                }
                let ore_for = |principal: u128| -> Result<u128> {
                    Ok(principal
                        .checked_mul(u128::from(deposit.remaining()?.0))
                        .ok_or_else(|| error("ore demand overflow"))?
                        .div_ceil(available)
                        + 2)
                };
                let mut grams = ore_for(demand)?;
                let (mut ore, mut debit) =
                    region.preview_extract_ore(id, Grams(u64::try_from(grams).map_err(error)?))?;
                // MINE1: the whole grams of a low-grade ore may round its
                // principal component below the lot (by less than a gram per
                // component); dig the shortfall's ore more. Lots that were
                // covered before take exactly the same ore as before.
                for _ in 0..4 {
                    let got = u128::from(ore.amount(substance).0) * 1_000_000;
                    if got >= demand {
                        break;
                    }
                    grams += ore_for(demand - got)?;
                    let next = region
                        .preview_extract_ore(id, Grams(u64::try_from(grams).map_err(error)?))?;
                    ore = next.0;
                    debit = next.1;
                }
                ore_debit = Some(debit);
                industrial_ore = MassInventory::new(
                    industrial_ore
                        .components()
                        .iter()
                        .chain(ore.components())
                        .map(|(s, m)| (*s, *m)),
                )?;
                world_stock(&ore, Phase::Solid)?
            }
        };
        // PROC5 raw-brine ports keep all actual non-water constituents; a
        // saltworks keeps the whole brine (SALT1b-2). Other intakes keep the
        // species they take; the rest returns upstream.
        let mut cleaned = Vec::new();
        let mut bypassed = Stock::default();
        let raw_lot = if raw_brine {
            let water = Chemical::new("H2O", Phase::Liquid)?;
            let lot = Stock::new(
                raw.items_slice()
                    .iter()
                    .filter(|(c, _)| *c != water)
                    .map(|(c, m)| (c.clone(), *m)),
            )?;
            subtract(&mut raw, &lot)?;
            // CER1d (question 3, case B): a dissolved species the process
            // has no data for (e.g. SO2(aq) from a kiln's flue gas) stays
            // with the water returned upstream.
            let canonical = brine::canonical_brine_stock(&lot)?;
            let (taken, passed) = process_takes(&canonical)?;
            merge(&mut raw, &passed)?;
            bypassed = passed;
            Some(taken)
        } else if whole_brine {
            Some(std::mem::take(&mut raw))
        } else {
            None
        };
        for (c, m) in sourcing
            .entries()
            .iter()
            .filter(|_| !raw_brine && !whole_brine)
        {
            let mut left = m.0;
            for (r, have) in raw.entries().clone() {
                if r.formula() == c.formula() {
                    let amount = left.min(have.0);
                    let part = Stock::new([(r, Micrograms(amount))])?;
                    subtract(&mut raw, &part)?;
                    left -= amount;
                    if left == 0 {
                        break;
                    }
                }
            }
            ensure(
                left == 0,
                &format!(
                    "source cannot supply required composition: {} {} missing {}ug",
                    feed.port,
                    c.formula(),
                    left
                ),
            )?;
            cleaned.push((c.clone(), *m));
        }
        let lot = if let Some(lot) = raw_lot {
            lot
        } else {
            Stock::new(cleaned)?
        };
        let costs = bundled_costs()?;
        let upstream_disposal = charge_value(
            mass(&raw)? as f64 / 1e9
                * if raw.water_mass().0 > 0 {
                    costs.liquid_waste_per_kg
                } else {
                    costs.solid_waste_per_kg
                },
        )?;
        let mut upstream_emission = None;
        if mass(&raw)? > 0 {
            let source_position = self.logistics.network().nodes()[&feed.source.node].position;
            upstream_emission = Some(self.emission_at(
                factory.id,
                source_position,
                &format!("upstream:{}", feed.port),
                raw,
                day,
            )?);
        }
        // ECON2b-1: a merchant chemical is bought from the city's market.
        let chemical = match (market, merchant::feed_chemical(feed)) {
            (Some(book), Some(chemical)) => Some(merchant::price_lot(book, chemical, &lot)?),
            _ => None,
        };
        let raw_cost = if let Some(purchase) = &chemical {
            purchase.silver
        } else if raw_brine || whole_brine {
            let mut actual = feed.clone();
            actual.daily_stock = lot.clone();
            purchase_cost(&actual, costs)?
        } else {
            purchase_cost(feed, costs)?
        };
        let mut prospective_logistics = None;
        let mut new_transit = None;
        let mut same_site = None;
        let transport = if from == factory.site {
            same_site = Some(lot);
            0
        } else {
            let mut logistics = self.logistics.clone();
            let mut request = feed.route.request.clone();
            request.from = from;
            request.amount =
                FreightGrams(u64::try_from(mass(&lot)?.div_ceil(1_000_000)).map_err(error)?);
            logistics.deposit(request.from, &request.cargo, request.amount)?;
            let shipment = logistics.dispatch_avoiding(&request, closed)?;
            let transport = logistics.shipments()[&shipment]
                .quote
                .cost_microcredits
                .div_ceil(1_000_000);
            new_transit = Some((
                shipment,
                Transit {
                    factory: factory.id,
                    port: feed.port.clone(),
                    stock: lot,
                },
            ));
            prospective_logistics = Some(logistics);
            transport
        };
        if raw_cost
            .saturating_add(transport)
            .saturating_add(upstream_disposal)
            > funds
        {
            return Ok(None);
        }
        // Every expected refusal happened above. Later errors abort the outer
        // day transaction; they must not be swallowed after a partial commit.
        if let Some((node, liters, parcel)) = water_debit {
            match parcel {
                // SALT1b-2: the liquor only; the crust stays in the node.
                Some(parcel) => {
                    self.environment.extract_parcel(node, &parcel)?;
                }
                None => {
                    self.environment.extract_water(node, liters)?;
                }
            }
        }
        if let Some(debit) = ore_debit {
            region.apply_ore_debit(debit);
        }
        if let Some(logistics) = prospective_logistics {
            self.logistics = logistics;
        }
        if let Some((id, transit)) = new_transit {
            self.transit.insert(id, transit);
        }
        self.external_inputs = external_inputs;
        self.internal_water = internal_water;
        self.industrial_ore = industrial_ore;
        if let Some(emission) = upstream_emission {
            if let Some(existing) = emissions
                .iter_mut()
                .find(|e| e.facility_id == emission.facility_id && e.port == emission.port)
            {
                ensure(
                    existing.position == emission.position && existing.release == emission.release,
                    "upstream reserve emission boundary",
                )?;
                merge(&mut existing.stock, &emission.stock)?;
            } else {
                emissions.push(emission);
            }
        }
        Ok(Some(Procurement {
            cost: raw_cost,
            transport,
            disposal: upstream_disposal,
            same_site,
            bypassed,
            chemical,
        }))
    }
    /// MINE1: the part of the regional warehouse's `cargo` stock that is
    /// one lot of `target` (taken by formula), or None when it holds less.
    fn depot_lot(&self, cargo: &str, target: &Stock) -> Result<Option<Stock>> {
        let Some(stock) = self.depot.get(cargo) else {
            return Ok(None);
        };
        let mut taken = Vec::new();
        for (c, m) in target.entries() {
            let mut left = m.0;
            for (have, amount) in stock.entries() {
                if left == 0 {
                    break;
                }
                if have.formula() == c.formula() {
                    let part = left.min(amount.0);
                    taken.push((have.clone(), Micrograms(part)));
                    left -= part;
                }
            }
            if left > 0 {
                return Ok(None);
            }
        }
        Ok(Some(Stock::new(taken)?))
    }
    /// MINE1: order one lot of a feed from the regional warehouse (the
    /// depot at the city): the lot's freight from the city is paid; the
    /// stock itself was already paid (mined or shipped in).
    fn procure_from_depot(
        &mut self,
        region: &Region,
        factory: &Factory,
        index: usize,
        funds: u64,
        closed: &std::collections::BTreeSet<chemifacta_logistics::LinkId>,
    ) -> Result<DepotLot> {
        let feed = &factory.feeds[index];
        let cargo = feed.material.cargo();
        let Some(taken) = self.depot_lot(cargo, &feed.daily_stock)? else {
            return Ok(DepotLot::NotAvailable);
        };
        let from = self.warehouse_node(region)?;
        let lot = feed.daily_stock.clone();
        let (transport, transit) = if from == factory.site {
            (0, None)
        } else {
            let mut logistics = self.logistics.clone();
            let mut request = feed.route.request.clone();
            request.from = from;
            request.amount =
                FreightGrams(u64::try_from(mass(&lot)?.div_ceil(1_000_000)).map_err(error)?);
            logistics.deposit(request.from, &request.cargo, request.amount)?;
            let shipment = match logistics.dispatch_avoiding(&request, closed) {
                Ok(shipment) => shipment,
                Err(
                    chemifacta_logistics::LogisticsError::NoRoute
                    | chemifacta_logistics::LogisticsError::Capacity,
                ) => return Ok(DepotLot::NotAvailable),
                Err(e) => return Err(e.into()),
            };
            let transport = logistics.shipments()[&shipment]
                .quote
                .cost_microcredits
                .div_ceil(1_000_000);
            (transport, Some((logistics, shipment)))
        };
        if transport > funds {
            return Ok(DepotLot::Funds);
        }
        let mut remaining = self.depot[cargo].clone();
        subtract(&mut remaining, &taken)?;
        if mass(&remaining)? == 0 {
            self.depot.remove(cargo);
        } else {
            self.depot.insert(cargo.into(), remaining);
        }
        let same_site = match transit {
            Some((logistics, shipment)) => {
                self.logistics = logistics;
                self.transit.insert(
                    shipment,
                    Transit {
                        factory: factory.id,
                        port: feed.port.clone(),
                        stock: lot,
                    },
                );
                None
            }
            None => Some(lot),
        };
        Ok(DepotLot::Procured {
            transport,
            same_site,
        })
    }
    /// MINE1: where each feed of factory `id` takes its next lot from now
    /// (port order): the warehouse first, then its built source.
    pub fn factory_feed_supplies(&self, id: u64) -> Result<Vec<(String, Material, FeedSupply)>> {
        let factory = self
            .factories
            .get(&id)
            .ok_or_else(|| error("missing factory"))?;
        let acid = self.factory_acid_supply(id)?;
        factory
            .feeds
            .iter()
            .filter(|f| !factory.retired_pot_feed(f))
            .map(|f| Ok((f.port.clone(), f.material, self.feed_supply(f, acid)?)))
            .collect()
    }
    /// MINE1: the supply of each feed of a quoted factory (before building).
    pub fn quote_feed_supplies(
        &self,
        quote: &FactoryQuote,
    ) -> Result<Vec<(String, Material, FeedSupply)>> {
        quote
            .feeds
            .iter()
            .map(|f| {
                Ok((
                    f.port.clone(),
                    f.material,
                    self.feed_supply(f, quote.acid_supply)?,
                ))
            })
            .collect()
    }
    fn feed_supply(&self, feed: &Feed, acid: Option<AcidSupply>) -> Result<FeedSupply> {
        // SALT1b-2: own salt first, then the city merchant.
        if let Some(port) = salt::SaltPort::of(feed) {
            let need = port.need(&feed.daily_stock)?;
            return Ok(match self.own_salt_sources(port, need)?.first() {
                Some(salt::OwnSaltSource::Warehouse { factory }) => {
                    FeedSupply::Warehouse { factory: *factory }
                }
                Some(salt::OwnSaltSource::Depot) => FeedSupply::Depot,
                None => FeedSupply::Merchant,
            });
        }
        if feed.material == Material::SulfuricAcid {
            return Ok(match acid {
                Some(AcidSupply::Warehouse { factory }) => FeedSupply::Warehouse { factory },
                Some(AcidSupply::Depot) => FeedSupply::Depot,
                _ => FeedSupply::Merchant,
            });
        }
        // HP1d: the makeup takes the warehouse's liquid ammonia first.
        if feed.material == Material::Ammonia && self.liquid_ammonia_nh3_kg()? > 0.0 {
            return Ok(FeedSupply::Depot);
        }
        if depot_feed(feed.material)
            && self
                .depot_lot(feed.material.cargo(), &feed.daily_stock)?
                .is_some()
        {
            return Ok(FeedSupply::Depot);
        }
        Ok(match feed.source.origin {
            Origin::Deposit(_) => FeedSupply::Deposit,
            Origin::Lake(_) => FeedSupply::Natural,
            Origin::Public if feed.material == Material::Water => FeedSupply::Natural,
            Origin::Public => FeedSupply::Merchant,
        })
    }
    /// CH1b: order one lot of an acid port from own acid (`own_acid_sources`,
    /// the factory being supplied included: a lead chamber may feed its
    /// nitre pot from its own warehouse). The lot carries the H2SO4 the port
    /// takes and, in proportion, everything else of the source (its water).
    /// A source the freight cannot reach today is skipped.
    fn procure_own_acid(
        &mut self,
        factory: &Factory,
        index: usize,
        funds: u64,
        closed: &std::collections::BTreeSet<chemifacta_logistics::LinkId>,
    ) -> Result<OwnAcid> {
        let feed = &factory.feeds[index];
        let h2so4 = Chemical::new("H2SO4", Phase::Liquid)?;
        let need = feed.daily_stock.mass(&h2so4).0;
        if need == 0 {
            return Ok(OwnAcid::NotAvailable);
        }
        for source in self.acid_sources_for(factory, need)? {
            let (from, stock) = match source {
                AcidSupply::Warehouse { factory: w } => (
                    if w == factory.id {
                        factory.site
                    } else {
                        self.factories[&w].site
                    },
                    self.warehouse[&w].clone(),
                ),
                AcidSupply::Depot => (
                    feed.source.node,
                    self.depot[Material::SulfuricAcid.cargo()].clone(),
                ),
                AcidSupply::Merchant => continue,
            };
            let lot = portion(&stock, need, stock.mass(&h2so4).0)?;
            ensure(lot.mass(&h2so4).0 == need, "own acid lot")?;
            let mut remaining = stock;
            subtract(&mut remaining, &lot)?;
            let (transport, transit) = if from == factory.site {
                (0, None)
            } else {
                let mut logistics = self.logistics.clone();
                let mut request = feed.route.request.clone();
                request.from = from;
                request.amount =
                    FreightGrams(u64::try_from(mass(&lot)?.div_ceil(1_000_000)).map_err(error)?);
                logistics.deposit(request.from, &request.cargo, request.amount)?;
                let shipment = match logistics.dispatch_avoiding(&request, closed) {
                    Ok(shipment) => shipment,
                    Err(
                        chemifacta_logistics::LogisticsError::NoRoute
                        | chemifacta_logistics::LogisticsError::Capacity,
                    ) => continue,
                    Err(e) => return Err(e.into()),
                };
                let transport = logistics.shipments()[&shipment]
                    .quote
                    .cost_microcredits
                    .div_ceil(1_000_000);
                (transport, Some((logistics, shipment)))
            };
            if transport > funds {
                return Ok(OwnAcid::Funds(source));
            }
            match source {
                AcidSupply::Warehouse { factory: w } => {
                    self.warehouse.insert(w, remaining);
                }
                _ => {
                    if mass(&remaining)? == 0 {
                        self.depot.remove(Material::SulfuricAcid.cargo());
                    } else {
                        self.depot
                            .insert(Material::SulfuricAcid.cargo().into(), remaining);
                    }
                }
            }
            let same_site = match transit {
                Some((logistics, shipment)) => {
                    self.logistics = logistics;
                    self.transit.insert(
                        shipment,
                        Transit {
                            factory: factory.id,
                            port: feed.port.clone(),
                            stock: lot,
                        },
                    );
                    None
                }
                None => Some(lot),
            };
            return Ok(OwnAcid::Procured {
                transport,
                same_site,
                source,
            });
        }
        Ok(OwnAcid::NotAvailable)
    }
    /// Returns an independently owned product lot and debits the warehouse once.
    /// Caller must consume this transfer on market/order success, or retain it.
    pub fn take_warehouse(
        &mut self,
        factory: u64,
        component: &str,
    ) -> Result<chemifacta_lab::Vessel> {
        self.take_warehouse_fraction(factory, component, 1.0)
    }
    /// Transfer a proportional lot, retaining each component's integer-µg
    /// remainder in the warehouse. The caller commits the enclosing sale.
    pub fn take_warehouse_fraction(
        &mut self,
        factory: u64,
        component: &str,
        fraction: f64,
    ) -> Result<chemifacta_lab::Vessel> {
        ensure(
            fraction.is_finite() && fraction > 0.0 && fraction <= 1.0,
            "warehouse fraction",
        )?;
        let stock = self
            .warehouse
            .get(&factory)
            .ok_or_else(|| error("missing warehouse"))?;
        let total = mass(stock)?;
        let amount = if fraction == 1.0 {
            total
        } else {
            (total as f64 * fraction).floor() as u128
        };
        self.take_warehouse_micrograms(factory, component, amount.min(total))
    }
    /// max_kg bounds the total physical dry lot, not the buyer's measured purity.
    pub fn take_warehouse_amount(
        &mut self,
        factory: u64,
        component: &str,
        max_kg: f64,
    ) -> Result<chemifacta_lab::Vessel> {
        ensure(max_kg.is_finite() && max_kg > 0.0, "warehouse amount")?;
        let stock = self
            .warehouse
            .get(&factory)
            .ok_or_else(|| error("missing warehouse"))?;
        let amount = ((max_kg * 1e9).floor() as u128).min(mass(stock)?);
        self.take_warehouse_micrograms(factory, component, amount)
    }
    fn take_warehouse_micrograms(
        &mut self,
        factory: u64,
        component: &str,
        amount: u128,
    ) -> Result<chemifacta_lab::Vessel> {
        ensure(
            self.factories
                .get(&factory)
                .is_some_and(|f| f.product().component() == component),
            "warehouse component",
        )?;
        let mut remaining = self
            .warehouse
            .get(&factory)
            .ok_or_else(|| error("missing warehouse"))?
            .clone();
        ensure(amount > 0, "empty warehouse transfer")?;
        let total = mass(&remaining)?;
        let stock = if amount == total {
            remaining.clone()
        } else {
            portion(&remaining, amount, total)?
        };
        ensure(mass(&stock)? > 0, "warehouse transfer rounds to zero")?;
        let vessel = stock_vessel(&stock)?;
        subtract(&mut remaining, &stock)?;
        let mut exports = self.product_exports.clone();
        merge(&mut exports, &stock)?;
        self.warehouse.insert(factory, remaining);
        self.product_exports = exports;
        Ok(vessel)
    }
    pub fn warehouse_vessel(&self, factory: u64) -> Result<chemifacta_lab::Vessel> {
        stock_vessel(
            self.warehouse
                .get(&factory)
                .ok_or_else(|| error("missing warehouse"))?,
        )
    }
    /// W1 regional depot of goods received from other regions (M11 cargo id).
    pub fn depot(&self) -> &BTreeMap<String, Stock> {
        &self.depot
    }
    /// Cumulative lots sent to other regions (planet boundary ledger, W1).
    pub fn interregion_out(&self) -> &Stock {
        &self.interregion_out
    }
    /// Cumulative lots received from other regions (planet boundary ledger, W1).
    pub fn interregion_in(&self) -> &Stock {
        &self.interregion_in
    }
    /// Cumulative standard seawater entering a coastal region's sea (W1).
    pub fn ocean_inputs(&self) -> &Stock {
        &self.ocean_inputs
    }
    /// Physical stock available for an inter-region shipment from `source`
    /// and its M11 cargo id. Read only.
    pub fn shipment_stock(&self, source: &ShipmentSource) -> Result<(String, Stock)> {
        match source {
            ShipmentSource::Warehouse { factory } => Ok((
                self.factories
                    .get(factory)
                    .ok_or_else(|| error("missing factory"))?
                    .product()
                    .cargo()
                    .into(),
                self.warehouse
                    .get(factory)
                    .ok_or_else(|| error("missing warehouse"))?
                    .clone(),
            )),
            ShipmentSource::Byproduct { factory } => Ok((
                Material::RecoveredAcid.cargo().into(),
                self.factories
                    .get(factory)
                    .ok_or_else(|| error("missing factory"))?
                    .byproducts
                    .clone(),
            )),
            ShipmentSource::Depot { cargo } => Ok((
                cargo.clone(),
                self.depot.get(cargo).cloned().unwrap_or_default(),
            )),
            ShipmentSource::DepotLot { key } => {
                let k = works::LotKey::from_code(key).ok_or_else(|| error("lot key"))?;
                let y = self
                    .warehouse_lot(&k)
                    .ok_or_else(|| error("missing warehouse lot"))?;
                let cargo = lot_cargo(&y.lot.material).ok_or_else(|| error("lot cargo"))?;
                Ok((cargo.into(), y.stock.clone()))
            }
            // A works item is not in the regional mass account.
            ShipmentSource::WorksItem { item } => {
                ensure(shippable_works_item(item), "works item not shipped")?;
                Ok((item.clone(), Stock::default()))
            }
            // PET1d-2: crude in a tank is not in the regional mass account
            // either.
            ShipmentSource::CrudeTank { well } => {
                ensure(
                    self.petroleum_works().tanks().contains_key(well),
                    "no crude tank",
                )?;
                Ok((CRUDE_TANK_CARGO.into(), Stock::default()))
            }
        }
    }
    /// MET1d-3: the cargo and µg a shipment source holds (a works item by
    /// its lot's mass).
    pub fn shipment_micrograms(&self, source: &ShipmentSource) -> Result<(String, u128)> {
        let (cargo, stock) = self.shipment_stock(source)?;
        if let ShipmentSource::WorksItem { item } = source {
            let kg = self.works_item_kg(item)?;
            return Ok((cargo, (kg * 1e9).floor() as u128));
        }
        if let ShipmentSource::CrudeTank { well } = source {
            let grams = self.petroleum_works().tanks()[well].grams;
            return Ok((cargo, u128::from(grams) * 1_000_000));
        }
        Ok((cargo, mass(&stock)?))
    }
    /// Every shippable lot of the region (warehouse, retained acid, depot),
    /// with its cargo id and µg, in a fixed order: factory id, then cargo id.
    /// Empty ones are left out.
    pub fn shipment_sources(&self) -> Vec<(ShipmentSource, String, u128)> {
        let mut candidates: Vec<ShipmentSource> = Vec::new();
        for &factory in self.factories.keys() {
            candidates.push(ShipmentSource::Warehouse { factory });
            candidates.push(ShipmentSource::Byproduct { factory });
        }
        for cargo in self.depot.keys() {
            candidates.push(ShipmentSource::Depot {
                cargo: cargo.clone(),
            });
        }
        // MET1d-3 (decision 2): ore, limestone and coal lots, fuel and pig iron.
        for (key, y) in self.warehouse_lots() {
            if lot_cargo(&y.lot.material).is_some() {
                candidates.push(ShipmentSource::DepotLot { key: key.code() });
            }
        }
        let crude = works::CRUDE_ITEMS.iter().map(|c| c.2);
        for item in SHIPPABLE_WORKS_ITEMS.into_iter().chain(crude) {
            candidates.push(ShipmentSource::WorksItem {
                item: item.to_owned(),
            });
        }
        // PET1d-2: the crude in the wells' tanks.
        for &well in self.petroleum_works().tanks().keys() {
            candidates.push(ShipmentSource::CrudeTank { well });
        }
        candidates
            .into_iter()
            .filter_map(|source| {
                let (cargo, total) = self.shipment_micrograms(&source).ok()?;
                (total > 0).then_some((source, cargo, total))
            })
            .collect()
    }
    /// MET1d-3: the freight (silver) of `micrograms` of a lot source from
    /// the places it lies at to the city (0 for the other sources, which lie
    /// at the city).
    pub fn shipment_haul(
        &self,
        region: &Region,
        source: &ShipmentSource,
        micrograms: u128,
    ) -> Result<u64> {
        match source {
            ShipmentSource::DepotLot { key } => {
                let k = works::LotKey::from_code(key).ok_or_else(|| error("lot key"))?;
                let y = self
                    .warehouse_lot(&k)
                    .ok_or_else(|| error("missing warehouse lot"))?;
                let mut road = self.haul(region)?;
                let city = road.city;
                let rate = road.per_kg(region, road.at(y.place), city)?.ok_or(
                    RegionalError::Logistics(chemifacta_logistics::LogisticsError::NoRoute),
                )?;
                charge_value(micrograms as f64 / 1e9 * rate)
            }
            ShipmentSource::WorksItem { item } => charge_value(
                self.item_to_city(region, item, micrograms as f64 / 1e9)?
                    .freight,
            ),
            ShipmentSource::CrudeTank { well } => {
                let tank = self
                    .petroleum_works()
                    .tanks()
                    .get(well)
                    .ok_or_else(|| error("no crude tank"))?;
                let mut road = self.haul(region)?;
                let city = road.city;
                let rate =
                    road.per_kg(region, tank.position, city)?
                        .ok_or(RegionalError::Logistics(
                            chemifacta_logistics::LogisticsError::NoRoute,
                        ))?;
                charge_value(micrograms as f64 / 1e9 * rate)
            }
            _ => Ok(0),
        }
    }
    /// MET1d-3 (decision 2): debit at most `max_micrograms` of a warehouse
    /// lot or works item for an inter-region shipment. A lot's mass leaves
    /// the regional account through the inter-region boundary (as other
    /// shipments); a works item leaves the works' account as shipped.
    pub fn dispatch_interregion_lot(
        &mut self,
        region: &Region,
        source: &ShipmentSource,
        max_micrograms: u128,
    ) -> Result<LotDispatch> {
        let (cargo, total) = self.shipment_micrograms(source)?;
        let amount = max_micrograms.min(total);
        ensure(amount > 0, "empty inter-region shipment")?;
        let haul_silver = self.shipment_haul(region, source, amount)?;
        match source {
            ShipmentSource::DepotLot { key } => {
                let k = works::LotKey::from_code(key).ok_or_else(|| error("lot key"))?;
                let held = self
                    .warehouse_lot(&k)
                    .ok_or_else(|| error("missing warehouse lot"))?
                    .clone();
                let ((stock, lot), rest) = mine::issue_part(&held, amount)?;
                self.set_warehouse_lot(&k, rest);
                let mut out = self.interregion_out.clone();
                merge(&mut out, &stock)?;
                self.interregion_out = out;
                Ok(LotDispatch {
                    cargo,
                    stock,
                    lot,
                    haul_silver,
                })
            }
            ShipmentSource::WorksItem { item } => {
                let lot = self.ship_works_item(region, item, amount as f64 / 1e9)?;
                Ok(LotDispatch {
                    cargo,
                    stock: Stock::default(),
                    lot,
                    haul_silver,
                })
            }
            ShipmentSource::CrudeTank { well } => {
                // The planet names the cargo by the item of its region and
                // family.
                let lot = self.ship_crude_tank(region, *well, amount)?;
                Ok(LotDispatch {
                    cargo,
                    stock: Stock::default(),
                    lot,
                    haul_silver,
                })
            }
            _ => Err(error("not a lot shipment")),
        }
    }
    /// MET1d-3: an arrived warehouse lot from region `from` (its source key
    /// `key`) joins the lot of the same origin received before, at the city.
    pub fn receive_interregion_lot(
        &mut self,
        from: u32,
        key: &str,
        stock: &Stock,
        lot: &chemifacta_core::metallurgy::lot::Lot,
    ) -> Result<()> {
        ensure(mass(stock)? > 0, "empty inter-region arrival")?;
        let k = format!("{from}:{key}");
        let next = match self.received_lots.remove(&k) {
            Some(mut held) => {
                merge(&mut held.stock, stock)?;
                held.lot = held.lot.merged(lot).map_err(error)?;
                held
            }
            None => mine::MineYard {
                stock: stock.clone(),
                lot: lot.clone(),
                place: None,
            },
        };
        self.received_lots.insert(k, next);
        let mut received = self.interregion_in.clone();
        merge(&mut received, stock)?;
        self.interregion_in = received;
        Ok(())
    }
    /// Debit a proportional lot of at most `max_micrograms` for an inter-region
    /// shipment (W1). The lot leaves this region's material balance through
    /// its inter-region boundary; the planet World owns it while in transit.
    pub fn dispatch_interregion(
        &mut self,
        source: &ShipmentSource,
        max_micrograms: u128,
    ) -> Result<(String, Stock)> {
        // MET1d-3: lot sources go by `dispatch_interregion_lot`.
        ensure(
            !matches!(
                source,
                ShipmentSource::DepotLot { .. }
                    | ShipmentSource::WorksItem { .. }
                    | ShipmentSource::CrudeTank { .. }
            ),
            "a lot shipment",
        )?;
        let (cargo, available) = self.shipment_stock(source)?;
        let total = mass(&available)?;
        let amount = max_micrograms.min(total);
        ensure(amount > 0, "empty inter-region shipment")?;
        let lot = if amount == total {
            available.clone()
        } else {
            portion(&available, amount, total)?
        };
        ensure(mass(&lot)? > 0, "inter-region lot rounds to zero")?;
        let mut remaining = available;
        subtract(&mut remaining, &lot)?;
        let mut out = self.interregion_out.clone();
        merge(&mut out, &lot)?;
        match source {
            ShipmentSource::Warehouse { factory } => {
                self.warehouse.insert(*factory, remaining);
            }
            ShipmentSource::Byproduct { factory } => {
                self.factories
                    .get_mut(factory)
                    .ok_or_else(|| error("missing factory"))?
                    .byproducts = remaining;
            }
            ShipmentSource::Depot { cargo } => {
                if mass(&remaining)? == 0 {
                    self.depot.remove(cargo);
                } else {
                    self.depot.insert(cargo.clone(), remaining);
                }
            }
            ShipmentSource::DepotLot { .. }
            | ShipmentSource::WorksItem { .. }
            | ShipmentSource::CrudeTank { .. } => {
                return Err(error("a lot shipment"));
            }
        }
        self.interregion_out = out;
        Ok((cargo, lot))
    }
    /// Credit an arrived inter-region lot to the regional depot (W1).
    pub fn receive_interregion(&mut self, cargo: &str, lot: &Stock) -> Result<()> {
        ensure(
            !cargo.is_empty() && mass(lot)? > 0,
            "empty inter-region arrival",
        )?;
        let mut stock = self.depot.get(cargo).cloned().unwrap_or_default();
        merge(&mut stock, lot)?;
        let mut received = self.interregion_in.clone();
        merge(&mut received, lot)?;
        self.depot.insert(cargo.into(), stock);
        self.interregion_in = received;
        Ok(())
    }
    /// Soda ash received from other regions (W3), as a dry lot. Read only.
    pub fn depot_product_vessel(&self) -> Result<Option<chemifacta_lab::Vessel>> {
        match self.depot.get(Material::Product.cargo()) {
            Some(stock) if mass(stock)? > 0 => Ok(Some(stock_vessel(stock)?)),
            _ => Ok(None),
        }
    }
    /// Sell or deliver the received soda ash (W3): the whole depot lot leaves
    /// the region like a warehouse product sale. Consume only after the
    /// buyer's inspection has succeeded.
    pub fn consume_depot_product(&mut self) -> Result<()> {
        let stock = self
            .depot
            .get(Material::Product.cargo())
            .cloned()
            .ok_or_else(|| error("missing depot product"))?;
        ensure(mass(&stock)? > 0, "empty depot product")?;
        let mut exports = self.product_exports.clone();
        merge(&mut exports, &stock)?;
        self.depot.remove(Material::Product.cargo());
        self.product_exports = exports;
        Ok(())
    }
    /// Consume only after the host's existing client inspection has succeeded.
    pub fn consume_warehouse(&mut self, factory: u64) -> Result<()> {
        let component = self
            .factories
            .get(&factory)
            .ok_or_else(|| error("missing factory"))?
            .product()
            .component();
        self.take_warehouse(factory, component)?;
        Ok(())
    }
    /// CH1b: goods of M11 cargo `cargo` received from other regions, as a
    /// lot (read only; None when there are none).
    pub fn depot_vessel(&self, cargo: &str) -> Result<Option<chemifacta_lab::Vessel>> {
        match self.depot.get(cargo) {
            Some(stock) if mass(stock)? > 0 => Ok(Some(stock_vessel(stock)?)),
            _ => Ok(None),
        }
    }
    /// CH1b: sell or deliver the whole depot lot of `cargo` (`consume_depot_product`
    /// for any cargo). Consume only after the buyer's inspection succeeded.
    pub fn consume_depot(&mut self, cargo: &str) -> Result<()> {
        let stock = self
            .depot
            .get(cargo)
            .cloned()
            .ok_or_else(|| error("missing depot lot"))?;
        ensure(mass(&stock)? > 0, "empty depot lot")?;
        let mut exports = self.product_exports.clone();
        merge(&mut exports, &stock)?;
        self.depot.remove(cargo);
        self.product_exports = exports;
        Ok(())
    }
    /// Exact environmental extraction. The returned world parcel is an assay
    /// projection quantized to grams, not a second physical lake inventory.
    pub fn extract_brine(
        &mut self,
        region: &mut Region,
        id: LakeId,
        liters: WaterLiters,
    ) -> Result<WaterParcel> {
        let lake = region
            .truth()
            .lakes()
            .iter()
            .find(|l| l.id == id)
            .ok_or_else(|| error("unknown lake"))?;
        let position = region
            .truth()
            .terrain()
            .position(lake.minimum)
            .ok_or_else(|| error("missing lake position"))?;
        self.extract_surface_water(region, position, liters)
    }
    /// Physical water remains owned by Environment, including river samples.
    /// The gram-quantized returned parcel is only the retained assay projection.
    pub fn extract_surface_water(
        &mut self,
        region: &mut Region,
        position: Position,
        liters: WaterLiters,
    ) -> Result<WaterParcel> {
        self.extract_surface_water_solutes(region, position, liters)
            .map(|(parcel, _)| parcel)
    }
    /// RES3a: `extract_surface_water` and the exact solutes the environment
    /// gave up (the parcel keeps four salts quantized to grams; an assay of
    /// the water needs the rest and the micrograms).
    pub fn extract_surface_water_solutes(
        &mut self,
        region: &mut Region,
        position: Position,
        liters: WaterLiters,
    ) -> Result<(WaterParcel, WaterSolutes)> {
        self.check_region(region)?;
        let node = match region.surface_target(position)? {
            SurveyTarget::Lake(id) => {
                ensure(
                    region.truth().lakes().iter().any(|l| l.id == id),
                    "unknown lake",
                )?;
                self.environment
                    .lake_node()
                    .ok_or_else(|| error("missing lake"))?
            }
            SurveyTarget::River(_) => self
                .environment
                .world_grid()
                .and_then(|g| g.water_node_at(position))
                .ok_or_else(|| error("missing river water node"))?,
            _ => return Err(error("surface water target")),
        };
        let mut next = self.clone();
        let mut world = region.clone();
        let stock = next.environment.extract_water(node, liters.0)?;
        let mut entries = Vec::new();
        for s in [
            Substance::NaCl,
            Substance::MgCl2,
            Substance::CaCl2,
            Substance::Na2SO4,
        ] {
            let c = Chemical::new(s.formula(), Phase::Aqueous)?;
            let n = stock.mass(&c).0 / 1_000_000;
            if n > 0 {
                entries.push((s, Grams(u64::try_from(n).map_err(error)?)));
            }
        }
        let parcel = WaterParcel {
            water: liters,
            salts: MassInventory::new(entries)?,
        };
        // Micrograms of the five neutral salts the water analyses name; the
        // rest of the solutes (not the water) is counted as `other_ug`.
        let mut named = BTreeMap::new();
        let mut named_total = 0_u128;
        // RES3b: the two bicarbonates after the five salts.
        for formula in [
            Substance::NaCl.formula(),
            Substance::KCl.formula(),
            Substance::MgCl2.formula(),
            Substance::CaCl2.formula(),
            Substance::Na2SO4.formula(),
            "Ca(HCO3)2",
            "Mg(HCO3)2",
        ] {
            let c = Chemical::new(formula, Phase::Aqueous)?;
            let ug = stock.mass(&c).0;
            if ug > 0 {
                named.insert(formula.to_string(), ug);
                named_total += ug;
            }
        }
        let other_ug = stock
            .total()?
            .0
            .saturating_sub(stock.water_mass().0)
            .saturating_sub(named_total);
        next.sync_projection(&mut world)?;
        *self = next;
        *region = world;
        Ok((
            parcel,
            WaterSolutes {
                salts_ug: named,
                other_ug,
            },
        ))
    }
    pub fn conservation_audit(&self, region: &Region) -> Result<MaterialAudit> {
        let env = self.environment.conservation_audit()?;
        let mut present = mass(&env.present)?;
        for d in region.truth().deposits() {
            present = checked(present, u128::from(d.remaining()?.0) * 1_000_000)?;
        }
        for f in self.factories.values() {
            for feed in &f.feeds {
                present = checked(present, mass(&feed.stock)?)?;
            }
            present = checked(present, mass(&f.byproducts)?)?;
        }
        for t in self.transit.values() {
            present = checked(present, mass(&t.stock)?)?;
        }
        for t in self.mine_transit.values() {
            present = checked(present, mass(&t.stock)?)?;
        }
        for y in self
            .mine_yards
            .values()
            .chain(self.depot_lots.values())
            .chain(self.received_lots.values())
        {
            present = checked(present, mass(&y.stock)?)?;
        }
        for seams in self
            .mine_seam_yards
            .values()
            .chain(self.depot_seam_lots.values())
        {
            for y in seams.values() {
                present = checked(present, mass(&y.stock)?)?;
            }
        }
        for s in self.warehouse.values() {
            present = checked(present, mass(s)?)?;
        }
        for s in self.depot.values() {
            present = checked(present, mass(s)?)?;
        }
        let exported = mass(&env.exported)?
            .checked_sub(mass(&self.internal_water)?)
            .ok_or_else(|| error("water ownership ledger"))?;
        let exported = checked(exported, mass(&self.product_exports)?)?;
        let exported = checked(exported, mass(&self.raw_sold)?)?;
        let exported = checked(exported, mass(&self.interregion_out)?)?;
        let exported = checked(exported, mass(&self.lots_issued)?)?;
        let inputs = checked(mass(&env.natural_inputs)?, mass(&self.external_inputs)?)?;
        let inputs = checked(inputs, mass(&self.interregion_in)?)?;
        let inputs = checked(inputs, mass(&self.ocean_inputs)?)?;
        // MET1d-1: the works' emissions into the environment (their mass
        // came from the forest and from lots already issued).
        let inputs = checked(inputs, mass(&self.works_emitted)?)?;
        // PET1b: water that came up from the oil reservoirs.
        let inputs = checked(inputs, mass(&self.petroleum.brine_released)?)?;
        let mut lhs = checked(self.initial_mass.0, inputs)?;
        let mut rhs = checked(present, exported)?;
        if self.process_rounding_ug >= 0 {
            lhs = checked(lhs, self.process_rounding_ug as u128)?;
        } else {
            rhs = checked(rhs, self.process_rounding_ug.unsigned_abs())?;
        }
        let world_balanced = region.conservation_audit()?.is_balanced();
        let logistics_balanced = self
            .logistics
            .conservation_audit()?
            .values()
            .all(|b| b.is_balanced());
        Ok(MaterialAudit {
            balanced: lhs == rhs && env.balanced && world_balanced && logistics_balanced,
            initial: self.initial_mass,
            external_inputs: Micrograms(inputs),
            present: Micrograms(present),
            exported: Micrograms(exported),
            process_rounding_ug: self.process_rounding_ug,
            interregion_out: Micrograms(mass(&self.interregion_out)?),
            interregion_in: Micrograms(mass(&self.interregion_in)?),
            ocean_inputs: Micrograms(mass(&self.ocean_inputs)?),
            world_balanced,
            environment_balanced: env.balanced,
            logistics_balanced,
        })
    }
    // All daily mutation paths preserve validated chemical/template structure.
    // Reparse/rebuild complete immutable definitions only at build/save/load;
    // every day still audits all physical mass and all subsystem balances.
    fn validate_daily(&self, region: &Region) -> Result<()> {
        self.check_region(region)?;
        ensure(
            self.environment.day() == self.day && self.logistics.day() == self.day,
            "subsystem day mismatch",
        )?;
        let node = self
            .environment
            .lake_node()
            .ok_or_else(|| error("missing lake"))?;
        ensure(
            u128::from(region.lake_water_projection().0)
                == self
                    .environment
                    .water_node_stock(node)
                    .ok_or_else(|| error("missing lake"))?
                    .water_mass()
                    .0
                    / 1_000_000_000,
            "lake read projection mismatch",
        )?;
        ensure(
            self.conservation_audit(region)?.balanced,
            "integrated daily material conservation",
        )?;
        // PET1b: the petroleum account, every day as well.
        ensure(
            self.petroleum.is_unused() || self.petroleum_balanced(region),
            "petroleum daily account",
        )?;
        // MET1d-1: the works' element account, every day as well.
        let has_hold = self.works.values().any(|w| {
            w.superphosphate.as_ref().is_some_and(|s| !s.den.is_empty())
                || w.ammonium_sulfate
                    .as_ref()
                    .is_some_and(|a| a.mother_liquor.is_some())
        });
        ensure(
            (self.works_store.is_empty() && self.works_released.is_empty() && !has_hold)
                || self.works_audit()?.balanced,
            "works daily element account",
        )
    }
    pub fn validate(&self, region: &Region) -> Result<()> {
        self.check_region(region)?;
        self.environment.validate()?;
        let lake_node = self
            .environment
            .lake_node()
            .ok_or_else(|| error("missing lake"))?;
        ensure(
            u128::from(region.lake_water_projection().0)
                == self
                    .environment
                    .water_node_stock(lake_node)
                    .ok_or_else(|| error("missing lake"))?
                    .water_mass()
                    .0
                    / 1_000_000_000,
            "lake read projection mismatch",
        )?;
        ensure(
            self.environment.day() == self.day && self.logistics.day() == self.day,
            "subsystem day mismatch",
        )?;
        ensure(
            self.transit.len() + self.mine_transit.len() == self.logistics.shipments().len(),
            "physical freight count",
        )?;
        ensure(
            self.next_id > self.factories.keys().max().copied().unwrap_or(0),
            "factory next id",
        )?;
        let model = ProcessModel::soda()?;
        let capacity_settings = CapacitySettings::bundled()?;
        for (id, f) in &self.factories {
            ensure(
                *id == f.id
                    && region
                        .truth()
                        .facilities()
                        .iter()
                        .any(|x| x.id == *id && x.position == f.position),
                "world factory reference",
            )?;
            ensure(self.warehouse.contains_key(id), "factory warehouse")?;
            let plan = f.solved()?;
            match (f.method.soda_route(), &f.lead_chamber) {
                // SALT1b-2: a saltworks' rating, its plan's halite, the crew
                // and units of the installation it bought.
                (None, None) if f.method == FactoryMethod::Saltworks => {
                    let design = f
                        .saltworks
                        .as_ref()
                        .ok_or_else(|| error("saltworks without a design"))?;
                    design.conditions.validate().map_err(error)?;
                    let capital = chemifacta_industry::saltworks::SaltworksCapital::bundled()?;
                    let ratio = match f.size {
                        FactorySize::Pilot => 1.0,
                        FactorySize::Industry => capital.industry_ratio,
                    };
                    capacity::validate_capacity_factor(f.capacity_factor)?;
                    ensure(
                        design.feed_water_kg_per_day
                            == capital.feed_water_kg_per_day(ratio, f.capacity_factor)
                            && f.product_kg_per_day == plan.product_kg_s * 86_400.0
                            && f.capacity == salt::saltworks_capacity(&plan)
                            && f.crew_per_shift == design.installation.crew
                            && f.shifts_per_day == 1
                            && f.crew_count == design.installation.crew
                            && f.equipment_count
                                == salt::saltworks_equipment_count(&design.installation)
                            && design.installation.construction_silver > 0
                            && f.ammonia_recovery_conditions.is_none()
                            && f.brine_purification.is_none()
                            && f.purification_installation.is_none()
                            && stored(&SodaSettings::default()) == f.settings,
                        "factory scale/settings",
                    )?;
                }
                (Some(route), None) => {
                    let settings = f.soda_settings();
                    validate_recovery_hardware(settings.ammonia_recovery_conditions.as_ref())?;
                    let capacity = capacity_settings.evaluate_scaled(
                        &model,
                        route,
                        &settings,
                        f.size,
                        f.capacity_factor,
                    )?;
                    // BAL6 P6: the crew of the design rating; a factory of an
                    // older save keeps the fixed crew of its size it was
                    // built with.
                    let crew = capacity_settings.crew_scaled(
                        &model,
                        route,
                        &settings,
                        f.size,
                        f.capacity_factor,
                        &capacity,
                    )?;
                    if let Some(installed) = &f.purification_installation {
                        let p = settings
                            .brine_purification
                            .as_ref()
                            .ok_or_else(|| error("purification installation without process"))?;
                        let expected =
                            chemifacta_industry::capital::PurificationEquipment::for_flow(
                                &p.conditions,
                                installed.equipment.design_flow_m3_s,
                                f.size.dimensions().fill_fraction,
                            )
                            .map_err(error)?;
                        // PROC5b.1 A1: the bought direct-heat units are the
                        // current sizing rule applied to their recorded duty.
                        let flux = model.parameters.heat_transfer_w_m2_k
                            * capacity_settings.heat_driving_difference_k;
                        let base = f.size.dimensions();
                        for unit in &installed.direct_heat_equipment {
                            ensure(
                                *unit
                                    == chemifacta_industry::capital::DirectHeatEquipment::for_duty(
                                        &unit.unit,
                                        unit.duty_watts,
                                        flux,
                                        base,
                                    )
                                    .map_err(error)?,
                                "direct-heat installation",
                            )?;
                        }
                        ensure(
                            !installed.direct_heat_equipment.is_empty()
                                && installed.equipment == expected
                                && installed.construction_silver
                                    == construction_silver(
                                        &model,
                                        route,
                                        &settings,
                                        f.size,
                                        f.capacity_factor,
                                        Some(&expected),
                                        &installed.direct_heat_equipment,
                                    )?,
                            "purification installation/invoice",
                        )?;
                    } else {
                        ensure(
                            capacity.purification_equipment.is_none(),
                            "missing purification installation",
                        )?;
                    }
                    let legacy = capacity_settings.legacy_crew(f.size);
                    let crew_matches = (f.crew_per_shift == crew.crew_per_shift
                        && f.shifts_per_day == crew.shifts_per_day
                        && f.crew_count == crew.crew_count()?)
                        || (f.crew_per_shift == legacy.crew_per_shift
                            && f.shifts_per_day == legacy.shifts_per_day
                            && f.crew_count == legacy.crew_count()?);
                    ensure(
                        f.product_kg_per_day == capacity.product_kg_per_day
                            && f.capacity == capacity
                            && crew_matches
                            && f.equipment_count
                                == chemifacta_industry::capital::installed_equipment_count(
                                    settings.flowsheet(&model, route)?.nodes.len() as u64,
                                    route,
                                    &settings,
                                )?
                            && stored(&settings) == f.settings,
                        "factory scale/settings",
                    )?;
                }
                (None, Some(design)) => {
                    // CH1b: the sulfur rating of the size and factor, the
                    // acid of the process at that rating, the rating's crew.
                    let sulfur = capacity_settings
                        .lead_chamber_sulfur_kg_per_day(f.size, f.capacity_factor)?;
                    let acid = plan
                        .lead_chamber
                        .as_ref()
                        .map(|p| p.metrics.product_h2so4_kg_per_day)
                        .ok_or_else(|| error("lead-chamber plan"))?;
                    let capacity = capacity_settings.lead_chamber_capacity(sulfur, acid);
                    let crew = capacity_settings.crew_for(
                        sulfur,
                        capacity_settings
                            .lead_chamber_sulfur_kg_per_day(FactorySize::Pilot, 1.0)?,
                    )?;
                    design.conditions.validate().map_err(error)?;
                    ensure(
                        design.sulfur_kg_per_day == sulfur
                            && f.product_kg_per_day == acid
                            && f.capacity == capacity
                            && f.crew_per_shift == crew.crew_per_shift
                            && f.shifts_per_day == crew.shifts_per_day
                            && f.crew_count == crew.crew_count()?
                            && f.equipment_count == lead_chamber_equipment_count(design)?
                            && f.ammonia_recovery_conditions.is_none()
                            // The fuel model revision does not concern a
                            // lead-chamber works (PROC3 saves 3, PROC2 2,
                            // older 0).
                            && [0.0, 2.0, 3.0].into_iter().any(|revision| {
                                let mut expected = stored(&SodaSettings::default());
                                expected[10] = revision;
                                expected == f.settings
                            }),
                        "factory scale/settings",
                    )?;
                }
                _ => return Err(error("factory method and design disagree")),
            }
            if let Some(abs) = &f.hcl_absorber {
                let max_ratio = works::WorksSettings::bundled()?
                    .hcl_absorber
                    .max_water_per_kg_nacl;
                ensure(
                    f.method == FactoryMethod::Sulfate
                        && abs.construction_silver > 0
                        && abs.water_per_kg_nacl.is_finite()
                        && (0.0..=max_ratio).contains(&abs.water_per_kg_nacl),
                    "hcl absorber state",
                )?;
            }
            let mut ports = std::collections::BTreeSet::new();
            ensure(
                f.feeds.iter().all(|f| ports.insert(&f.port)),
                "duplicate factory input",
            )?;
            ensure(
                f.feeds
                    .iter()
                    .filter(|p| !p.daily_stock.entries().is_empty())
                    .count()
                    == plan
                        .loads
                        .iter()
                        .filter(|l| {
                            l.incoming && l.transport_required && l.mass_kg_per_t_product > 0.0
                        })
                        .count(),
                "missing factory input",
            )?;
            let expected = plan
                .loads
                .iter()
                .filter(|l| !l.incoming)
                .map(|l| Ok((l.port.clone(), load_stock(l, f.product_kg_per_day)?)))
                .filter(|x| {
                    x.as_ref()
                        .map_or(true, |(_, s)| s.total().map_or(true, |m| m.0 > 0))
                })
                .collect::<Result<BTreeMap<_, _>>>()?;
            ensure(expected == f.outputs, "factory output templates")?;
            // ECON2b-1: the latest merchant chemical purchases.
            ensure(
                f.merchant_last
                    .values()
                    .all(|r| r.is_valid() && r.day <= self.day),
                "factory merchant purchases",
            )?;
            ensure(
                !f.ammonia_nox || f.lead_chamber.is_some(),
                "ammonia burner without a lead chamber",
            )?;
            for feed in &f.feeds {
                if feed.daily_stock.entries().is_empty() {
                    ensure(
                        f.brine_purification.is_some()
                            || f.saltworks.is_some()
                            || f.lead_chamber.is_some(),
                        "retired port without migration",
                    )?;
                    continue;
                }
                ensure(
                    feed.source.known(region.knowledge()),
                    "factory source is not surveyed",
                )?;
                // CH1b / BAL7b: imported nitre, merchant salt, and merchant
                // sulfuric acid keep the price they were built with; no other
                // feed overrides the uniform prices.
                ensure(
                    feed.silver_per_kg.is_none_or(|p| {
                        p.is_finite()
                            && p >= 0.0
                            && matches!(
                                feed.material,
                                Material::Nitre | Material::Salt | Material::SulfuricAcid
                            )
                            && feed.source.origin == Origin::Public
                    }),
                    "factory feed price",
                )?;
                // SALT1b-2: a merchant salt feed buys its lot holding its
                // daily halite; no other feed has a merchant lot.
                let merchant_salt =
                    feed.material == Material::Salt && feed.source.origin == Origin::Public;
                let covers = match (&feed.merchant_lot, salt::SaltPort::of(feed)) {
                    (Some(lot), Some(port)) => {
                        let need = port.need(&feed.daily_stock)?;
                        need > 0 && port.measure(lot)? >= need
                    }
                    (None, _) => true,
                    (Some(_), None) => false,
                };
                ensure(
                    merchant_salt == feed.merchant_lot.is_some()
                        && (!merchant_salt || feed.silver_per_kg.is_some())
                        && covers,
                    "merchant salt lot",
                )?;
                ensure(
                    feed.route.request.from == feed.source.node
                        && feed.route.request.to == f.site
                        && feed.route.request.cargo == feed.material.cargo()
                        && u128::from(feed.route.request.amount.0)
                            == mass(&feed.daily_stock)?.div_ceil(1_000_000),
                    "factory freight endpoints",
                )?;
                let load = plan
                    .loads
                    .iter()
                    .find(|l| l.incoming && l.port == feed.port)
                    .ok_or_else(|| error("factory input template"))?;
                ensure(
                    load_stock(load, f.product_kg_per_day)? == feed.daily_stock,
                    "factory feed template",
                )?;
            }
        }
        for (id, t) in &self.transit {
            let shipment = self
                .logistics
                .shipments()
                .get(id)
                .ok_or_else(|| error("physical shipment reference"))?;
            let factory = self
                .factories
                .get(&t.factory)
                .ok_or_else(|| error("shipment factory"))?;
            ensure(
                factory.feeds.iter().any(|f| f.port == t.port)
                    && shipment.quote.request.to == factory.site,
                "shipment destination",
            )?;
        }
        self.validate_lines(region)?;
        self.validate_mines(region)?;
        self.validate_works(region)?;
        self.validate_petroleum(region)?;
        ensure(
            self.conservation_audit(region)?.balanced,
            "integrated material conservation",
        )
    }
    pub fn save_json(&self) -> Result<Vec<u8>> {
        #[derive(Serialize)]
        struct Save<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            ledger: Option<chemifacta_core::ledger::LedgerStamp>,
            version: u32,
            runtime: &'a RegionalIndustry,
        }
        let bytes = serde_json::to_vec(&Save {
            ledger: (!LEGACY_ENVIRONMENT.with(|flag| flag.get()))
                .then(chemifacta_core::ledger::LedgerStamp::current),
            version: 3,
            runtime: self,
        })
        .map_err(error)?;
        ensure(bytes.len() <= 128 * 1024 * 1024, "regional save too large")?;
        Ok(bytes)
    }
    /// This runtime archive with the environment in its pre-W4 version 2
    /// form: byte for byte what the pre-W4 implementation wrote for the same
    /// state (fixtures that compare with it). `load_json` reads both.
    #[doc(hidden)]
    pub fn save_json_legacy(&self) -> Result<Vec<u8>> {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                LEGACY_ENVIRONMENT.with(|legacy| legacy.set(false));
            }
        }
        LEGACY_ENVIRONMENT.with(|legacy| legacy.set(true));
        let _reset = Reset;
        self.save_json()
    }
    /// Missing/old runtime data is rejected; legacy migration must be explicit.
    pub fn load_json(bytes: &[u8], region: &Region) -> Result<Self> {
        Self::load_json_with_prices(bytes, region, None)
    }
    /// SALT1b-4: `load_json` with the planet's merchant prices for `region`.
    pub fn load_json_with_prices(
        bytes: &[u8],
        region: &Region,
        prices: Option<MerchantPrices>,
    ) -> Result<Self> {
        ensure(bytes.len() <= 128 * 1024 * 1024, "regional save too large")?;
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Save {
            #[serde(default)]
            ledger: Option<chemifacta_core::ledger::LedgerStamp>,
            version: u32,
            runtime: serde_json::Value,
        }
        let save: Save = serde_json::from_slice(bytes).map_err(error)?;
        ensure(
            save.ledger.as_ref().is_none_or(|h| h.validate().is_ok()),
            "unsupported ledger schema",
        )?;
        ensure(
            save.version == 3,
            "unsupported regional save version; pre-BAL2 factory capacity/staffing requires explicit migration",
        )?;
        // PROC4: the new apparatus defaults also change derived capacity and
        // daily recipes. Detect absence before serde fills the conditions;
        // otherwise an old finite factory fails validation, or keeps buying
        // the old (insufficient) milk water. No archive version is added.
        let old_lime: Vec<u64> = save
            .runtime
            .get("factories")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flat_map(|f| f.iter())
            .filter(|(_, f)| {
                f.get("ammonia_recovery_conditions")
                    .is_some_and(|c| c.is_object() && c.get("lime_stage").is_none())
            })
            .map(|(id, _)| id.parse().map_err(error))
            .collect::<Result<_>>()?;
        let old_brine: Vec<u64> = save
            .runtime
            .get("factories")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flat_map(|f| f.iter())
            .filter(|(_, f)| {
                let active = f
                    .get("brine_purification")
                    .and_then(|p| p.get("conditions"))
                    .and_then(|p| p.get("method"))
                    .and_then(|m| m.as_str())
                    == Some("lime_soda");
                f.get("brine_purification").is_none()
                    || (active
                        && (f
                            .get("capacity")
                            .and_then(|c| c.get("purification_equipment"))
                            .is_none_or(|e| !e.is_object())
                            || f.get("purification_installation").is_none()))
            })
            .map(|(id, _)| id.parse().map_err(error))
            .collect::<Result<_>>()?;
        // PROC5b.1 A1: soda trains rated before the direct-heat rule.
        let old_heat_rule: Vec<u64> = save
            .runtime
            .get("factories")
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flat_map(|f| f.iter())
            .filter(|(_, f)| {
                f.get("lead_chamber").is_none_or(serde_json::Value::is_null)
                    && f.get("saltworks").is_none_or(serde_json::Value::is_null)
                    && f.get("capacity")
                        .and_then(|c| c.get("direct_heat_equipment"))
                        .is_none_or(|e| !e.is_array())
            })
            .map(|(id, _)| id.parse().map_err(error))
            .collect::<Result<_>>()?;
        let mut runtime: Self = serde_json::from_value(save.runtime).map_err(error)?;
        runtime.repair_places()?;
        runtime.adopt_lime_defaults(&old_lime)?;
        runtime.adopt_brine_templates(region, &old_brine)?;
        runtime.adopt_direct_heat_rule(region, &old_heat_rule)?;
        // R3d C2 compatibility: keep schema version 3 and rebuild derived
        // Solvay capacity/daily-rate/feed/output templates when loading a save
        // from an earlier recovery model, after verifying the stored conditions.
        runtime.adopt_r3d_still(region)?;
        // SALT1b-2 (decision 7) / SALT1b-4 (rule 5): salt ports of older saves
        // buy from the city merchant at the current merchant salt price.
        runtime.adopt_merchant_salt(region, prices.clone())?;
        // SALT1b-3: sulfate works adopt the salt they buy (impurities and water).
        runtime.adopt_salt_feed(region, prices)?;
        runtime.validate(region)?;
        runtime.migrate_transport(region)?;
        Ok(runtime)
    }
    /// Rebuild only future templates. Inventories, historical money and
    /// rounding, sources, and booked shipments keep their saved values.
    fn adopt_lime_defaults(&mut self, ids: &[u64]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let model = process_model()?;
        let ratings = CapacitySettings::bundled()?;
        let costs = bundled_costs()?;
        let labor = crate::EconomyConfig::bundled()?.labor_per_equipment_day;
        for id in ids {
            let f = self
                .factories
                .get_mut(id)
                .ok_or_else(|| error("missing lime factory"))?;
            let route = f
                .method
                .soda_route()
                .ok_or_else(|| error("lime conditions on non-soda works"))?;
            if route != SodaRoute::Solvay {
                continue;
            }
            let settings = f.soda_settings();
            validate_recovery_hardware(settings.ammonia_recovery_conditions.as_ref())?;
            let plan = f.solved()?;
            let capacity =
                ratings.evaluate_scaled(model, route, &settings, f.size, f.capacity_factor)?;
            let crew = ratings.crew_scaled(
                model,
                route,
                &settings,
                f.size,
                f.capacity_factor,
                &capacity,
            )?;
            // BAL6 already preserves the fixed crew of older factories.
            // Changing the chemical model must not silently revoke it.
            let legacy = ratings.legacy_crew(f.size);
            let crew = if f.crew_per_shift == legacy.crew_per_shift
                && f.shifts_per_day == legacy.shifts_per_day
                && f.crew_count == legacy.crew_count()?
            {
                capacity::Crew {
                    crew_per_shift: legacy.crew_per_shift,
                    shifts_per_day: legacy.shifts_per_day,
                }
            } else {
                crew
            };
            let mut old_feeds = std::mem::take(&mut f.feeds);
            let mut feeds = Vec::new();
            let mut outputs = BTreeMap::new();
            for load in &plan.loads {
                let stock = load_stock(load, capacity.product_kg_per_day)?;
                if mass(&stock)? == 0 {
                    continue;
                }
                if !load.incoming {
                    outputs.insert(load.port.clone(), stock);
                    continue;
                }
                if !load.transport_required {
                    continue;
                }
                let index = old_feeds
                    .iter()
                    .position(|feed| {
                        feed.port == load.port
                            || (load.port == "slaking-water-intake:feed"
                                && feed.port == "slaking-water:feed")
                    })
                    .ok_or_else(|| error("old lime factory input missing"))?;
                let mut feed = old_feeds.remove(index);
                ensure(
                    feed.material == plan.classify(load)?,
                    "old lime factory material",
                )?;
                let previous_port = std::mem::replace(&mut feed.port, load.port.clone());
                if previous_port != feed.port {
                    for transit in self
                        .transit
                        .values_mut()
                        .filter(|t| t.factory == *id && t.port == previous_port)
                    {
                        transit.port = feed.port.clone();
                    }
                }
                feed.daily_stock = stock;
                let mut request = feed.route.request.clone();
                request.amount = FreightGrams(
                    u64::try_from(mass(&feed.daily_stock)?.div_ceil(1_000_000)).map_err(error)?,
                );
                feed.route = self
                    .logistics
                    .network()
                    .route(self.logistics.catalog(), &request)?;
                feeds.push(feed);
            }
            ensure(
                old_feeds.is_empty(),
                "old lime factory has extra input ports",
            )?;
            let mut operating = crew
                .crew_count()?
                .checked_mul(labor)
                .ok_or_else(|| error("labor overflow"))?;
            let add = |a: u64, b: u64| {
                a.checked_add(b)
                    .ok_or_else(|| error("operating cost overflow"))
            };
            for feed in &feeds {
                operating = add(operating, purchase_cost(feed, costs)?)?;
                operating = add(operating, feed.route.cost_microcredits.div_ceil(1_000_000))?;
            }
            operating = add(operating, disposal_cost(&outputs, costs)?)?;
            operating = add(
                operating,
                charge_value(
                    plan.external_heating_gj_per_t * capacity.product_kg_per_day / 1000.0
                        * costs.external_heat_per_gj,
                )?,
            )?;
            f.product_kg_per_day = capacity.product_kg_per_day;
            f.capacity = capacity;
            f.crew_per_shift = crew.crew_per_shift;
            f.shifts_per_day = crew.shifts_per_day;
            f.crew_count = crew.crew_count()?;
            f.operating_silver_per_day = operating;
            f.feeds = feeds;
            f.outputs = outputs;
            f.equipment_count = chemifacta_industry::capital::installed_equipment_count(
                settings.flowsheet(model, route)?.nodes.len() as u64,
                route,
                &settings,
            )?;
            f.process_cache = ProcessCache::default();
        }
        Ok(())
    }
    /// R3d (compatibility C2, no schema version bump): saves written before R3d
    /// under schema version 3 store valid `ammonia_recovery_conditions` and
    /// `settings`, together with `capacity`, `product_kg_per_day`, and future
    /// `feeds`/`outputs` derived from the older cross-current/double-heat still.
    /// Keep all tampering checks on the stored conditions (`settings`, recovery
    /// hardware, installed equipment count) intact, and replace only the
    /// consistency check on those derived templates by rebuilding them via
    /// `refresh_existing_brine_templates` (same mechanism as PROC5b), leaving
    /// warehouse inventories, in-flight transit, ledger, and past history
    /// untouched.
    fn adopt_r3d_still(&mut self, region: &Region) -> Result<()> {
        let model = process_model()?;
        let ratings = CapacitySettings::bundled()?;
        let mut moved = Vec::new();
        for (&id, f) in &self.factories {
            if f.lead_chamber.is_some()
                || f.saltworks.is_some()
                || f.ammonia_recovery_conditions.is_none()
            {
                continue;
            }
            let route = f
                .method
                .soda_route()
                .ok_or_else(|| error("ammonia recovery conditions on non-soda works"))?;
            if route != SodaRoute::Solvay {
                continue;
            }
            let settings = f.soda_settings();
            validate_recovery_hardware(settings.ammonia_recovery_conditions.as_ref())?;
            ensure(stored(&settings) == f.settings, "factory scale/settings")?;
            ensure(
                f.equipment_count
                    == chemifacta_industry::capital::installed_equipment_count(
                        settings.flowsheet(model, route)?.nodes.len() as u64,
                        route,
                        &settings,
                    )?,
                "factory scale/settings",
            )?;
            let capacity =
                ratings.evaluate_scaled(model, route, &settings, f.size, f.capacity_factor)?;
            let plan = f.solved()?;
            let expected_outputs = plan
                .loads
                .iter()
                .filter(|l| !l.incoming)
                .map(|l| Ok((l.port.clone(), load_stock(l, capacity.product_kg_per_day)?)))
                .filter(|x| {
                    x.as_ref()
                        .map_or(true, |(_, s)| s.total().map_or(true, |m| m.0 > 0))
                })
                .collect::<Result<BTreeMap<_, _>>>()?;
            let mut feed_mismatch = false;
            for load in plan
                .loads
                .iter()
                .filter(|l| l.incoming && l.transport_required && l.mass_kg_per_t_product > 0.0)
            {
                let expected = load_stock(load, capacity.product_kg_per_day)?;
                match f.feeds.iter().find(|feed| feed.port == load.port) {
                    Some(feed) if feed.daily_stock == expected => {}
                    _ => {
                        feed_mismatch = true;
                        break;
                    }
                }
            }
            if f.product_kg_per_day != capacity.product_kg_per_day
                || f.capacity != capacity
                || expected_outputs != f.outputs
                || feed_mismatch
            {
                moved.push(id);
            }
        }
        if moved.is_empty() {
            return Ok(());
        }
        self.refresh_existing_brine_templates(region, &moved)?;
        for id in &moved {
            let f = &self.factories[id];
            let Some(route) = f.method.soda_route() else {
                continue;
            };
            let settings = f.soda_settings();
            let Some(installed) = &f.purification_installation else {
                continue;
            };
            let expected = installed.equipment.clone();
            let construction = construction_silver(
                model,
                route,
                &settings,
                f.size,
                f.capacity_factor,
                Some(&expected),
                &installed.direct_heat_equipment,
            )?;
            let f = self.factories.get_mut(id).expect("factory");
            if let Some(inst) = &mut f.purification_installation {
                inst.construction_silver = construction;
            }
        }
        Ok(())
    }
    /// T1 (coordinator decision 2026-11-10): a runtime saved with older
    /// transport coefficients (before BAL4) moves to the current ones after
    /// loading: later lots pay the current rates and wagonways can be built;
    /// lots already on their way keep the cost and schedule fixed at
    /// dispatch. A runtime the migration cannot move (for example a booked
    /// day above a new capacity) keeps its saved coefficients (M11's rule).
    /// Only saves on the bundled pre-BAL4 catalogue (its M11 provenance)
    /// move; saves with the current coefficients or with a catalogue made on
    /// purpose (tests, benchmarks) keep theirs.
    fn migrate_transport(&mut self, region: &Region) -> Result<()> {
        if self.logistics.catalog().provenance != chemifacta_logistics::M11_PROVENANCE {
            return Ok(());
        }
        let mut next = self.clone();
        let catalog = PublicScenario::catalog().map_err(error)?;
        match next.logistics.migrate_catalog(catalog) {
            Ok(true) if next.validate(region).is_ok() => *self = next,
            Ok(_) | Err(_) => {}
        }
        Ok(())
    }
    /// Whether this runtime's freight runs on the current transport
    /// coefficients (false: a save the migration could not move).
    /// CH1b: process cargo a runtime has not adopted yet (it adopts them when
    /// it first needs them) do not make its coefficients old.
    pub fn transport_is_current(&self) -> Result<bool> {
        let current = PublicScenario::catalog().map_err(error)?.canonical()?;
        Ok(current
            == PublicScenario::with_process_cargo(self.logistics.catalog()).map_err(error)?)
    }
}
/// CH1b: the heat to boil 1 kg of water off at 298.15 K, GJ: the standard
/// enthalpy of vaporization 44.004 kJ/mol (CODATA: H2O(l) -285.830, H2O(g)
/// -241.826 kJ/mol) / 18.015 g/mol. The acid's heat of dilution is ignored.
const WATER_VAPORIZATION_GJ_PER_KG: f64 = 2.4426e-3;
struct FeedSurplus {
    /// (feed index, the part of its stock that leaves).
    ports: Vec<(usize, Stock)>,
    water: Stock,
    other: Stock,
}
/// CER1d (the coordinator's answer to question 3, case B): a canonical
/// raw-brine lot split into what the soda process can evaluate (species its
/// high-temperature data hold) and the rest (e.g. SO2(aq) from a kiln's flue
/// gas), which is returned upstream instead of failing the day.
fn process_takes(stock: &Stock) -> Result<(Stock, Stock)> {
    let model = process_model()?;
    let Some(db) = model.thermochemistry.as_ref() else {
        return Ok((stock.clone(), Stock::default()));
    };
    let mut taken = Vec::new();
    let mut passed = Vec::new();
    for (c, m) in stock.entries() {
        let phase = match c.phase() {
            Phase::Gas => chemifacta_core::species::Phase::Gas,
            Phase::Liquid => chemifacta_core::species::Phase::Liquid,
            Phase::Solid => chemifacta_core::species::Phase::Solid,
            Phase::Aqueous => chemifacta_core::species::Phase::Aqueous,
        };
        let known = model
            .species(c.formula(), phase)
            .is_ok_and(|s| db.get(&s).is_some());
        if known {
            taken.push((c.clone(), *m));
        } else {
            passed.push((c.clone(), *m));
        }
    }
    Ok((Stock::new(taken)?, Stock::new(passed)?))
}
/// CH1b / SALT1b-2: what the ports of `material` (sulfuric acid, salt) hold
/// beyond the species of their daily lot (H2SO4; halite).
fn feed_surplus(factory: &Factory, material: Material) -> Result<FeedSurplus> {
    let mut surplus = FeedSurplus {
        ports: Vec::new(),
        water: Stock::default(),
        other: Stock::default(),
    };
    for (index, feed) in factory.feeds.iter().enumerate() {
        if feed.material != material {
            continue;
        }
        let extra = Stock::new(
            feed.stock
                .entries()
                .iter()
                .filter(|(c, _)| feed.daily_stock.mass(c).0 == 0)
                .map(|(c, m)| (c.clone(), *m)),
        )?;
        if mass(&extra)? == 0 {
            continue;
        }
        for (c, m) in extra.entries() {
            let part = Stock::new([(c.clone(), *m)])?;
            if c.formula() == Chemical::new("H2O", Phase::Liquid)?.formula() {
                merge(&mut surplus.water, &part)?;
            } else {
                merge(&mut surplus.other, &part)?;
            }
        }
        surplus.ports.push((index, extra));
    }
    Ok(surplus)
}
fn load_stock(
    load: &chemifacta_process::soda::LocationLoad,
    product_kg_per_day: f64,
) -> Result<Stock> {
    ensure(
        product_kg_per_day.is_finite() && product_kg_per_day > 0.0,
        "invalid factory capacity",
    )?;
    let stock = kg_stock(
        load.species_kg_per_t_product
            .iter()
            .map(|(s, kg)| Ok((Chemical::from_species(s)?, kg * product_kg_per_day / 1000.0)))
            .collect::<Result<Vec<_>>>()?,
    )?;
    if load.port == "raw-brine-intake:feed" || load.port == salt::SALT_DISSOLVER_PORT {
        brine::canonical_brine_stock(&stock)
    } else {
        Ok(stock)
    }
}
fn contains(stock: &Stock, target: &Stock) -> bool {
    target
        .items_slice()
        .iter()
        .all(|(c, m)| stock.mass(c).0 >= m.0)
}
/// How many whole daily lots `stock` holds, counted up to `limit` (T1).
fn lots_held(stock: &Stock, lot: &Stock, limit: u64) -> Result<u64> {
    let mut held = 0;
    let mut need = lot.clone();
    while held < limit && contains(stock, &need) {
        held += 1;
        merge(&mut need, lot)?;
    }
    Ok(held)
}
fn world_stock(stock: &MassInventory, phase: Phase) -> Result<Stock> {
    Ok(Stock::new(
        stock
            .components()
            .iter()
            .map(|(s, m)| {
                Ok((
                    Chemical::new(s.formula(), phase)?,
                    Micrograms(u128::from(m.0) * 1_000_000),
                ))
            })
            .collect::<Result<Vec<_>>>()?,
    )?)
}
fn stock_vessel(stock: &Stock) -> Result<chemifacta_lab::Vessel> {
    let table = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
    let mut vessel = chemifacta_lab::Vessel::empty(chemifacta_lab::VesselSpec::beaker(1e6));
    for (c, m) in stock.entries() {
        let formula =
            chemifacta_core::formula::Formula::parse(c.formula(), &table).map_err(error)?;
        let molar_mass = formula.molar_mass(&table).map_err(error)?.0;
        vessel.inventory.push(chemifacta_lab::ChemicalAmount {
            formula: c.formula().into(),
            phase: match c.phase() {
                Phase::Solid => chemifacta_lab::Phase::Solid,
                Phase::Liquid => chemifacta_lab::Phase::Liquid,
                Phase::Gas => chemifacta_lab::Phase::Gas,
                Phase::Aqueous => chemifacta_lab::Phase::Aqueous,
            },
            mol: m.0 as f64 / 1e9 / molar_mass,
        });
    }
    Ok(vessel)
}
struct AbsorbedHclOutcome {
    recovered: Option<(Stock, chemifacta_core::metallurgy::lot::Lot)>,
    residual: Stock,
    rounding_ug: i128,
}

fn absorb_leblanc_hcl(
    gas_stock: &Stock,
    absorbent_h2o_ug: u128,
    daily_nacl_kg: f64,
    absorber: &mut HclAbsorberState,
) -> Result<AbsorbedHclOutcome> {
    use chemifacta_core::{
        element::ElementTable,
        fertilizer::{
            Amounts, CL_MINUS_RECORD, H_PLUS_RECORD, MATERIAL_HYDROCHLORIC_ACID, MATERIAL_WATER,
            hcl::{HclAbsorptionSettings, absorb_hcl},
            lots,
            params::params as fert_params,
        },
        metallurgy::lot::{Component, Lot, species_molar_mass_formula},
    };
    let hcl_chem = Chemical::new("HCl", Phase::Gas)?;
    let h2o_gas_chem = Chemical::new("H2O", Phase::Gas)?;
    let gas_hcl_ug = gas_stock.entries().get(&hcl_chem).map_or(0, |m| m.0);
    let gas_h2o_ug = gas_stock.entries().get(&h2o_gas_chem).map_or(0, |m| m.0);
    let gas_hcl_kg = gas_hcl_ug as f64 / 1e9;
    let gas_h2o_kg = gas_h2o_ug as f64 / 1e9;

    if absorber.water_per_kg_nacl <= 0.0 || absorbent_h2o_ug == 0 || gas_hcl_kg <= 0.0 {
        absorber.last_recovered_kg_per_day = 0.0;
        absorber.last_hcl_mass_fraction = 0.0;
        absorber.last_emitted_hcl_kg_per_day = gas_hcl_kg;
        absorber.last_recovery_fraction = 0.0;
        return Ok(AbsorbedHclOutcome {
            recovered: None,
            residual: gas_stock.clone(),
            rounding_ug: 0,
        });
    }

    let cfg = &works::WorksSettings::bundled()?.hcl_absorber;
    let fert_p = fert_params().map_err(error)?;
    let elements = ElementTable::builtin().map_err(|e| error(e.to_string()))?;
    let m = |f: &str| species_molar_mass_formula(f, &elements).map_err(error);
    let (h_m, cl_m, h2o_m, hcl_m) = (m("H")?, m("Cl")?, m("H2O")?, m("HCl")?);
    let gas_lot = lots::hcl_gas_stream(
        gas_hcl_kg / hcl_m,
        gas_h2o_kg / h2o_m,
        0.0,
        "leblanc-salt-cake",
    )
    .map_err(error)?;
    let water_kg = absorbent_h2o_ug as f64 / 1e9;
    let water_lot = lots::water(water_kg, "absorber-water", &elements).map_err(error)?;
    let ua_w_per_k = cfg.cooling_w_per_k_per_t_nacl_day
        * (daily_nacl_kg / 1000.0).max(1e-6)
        * (86_400.0 / fert_p.hcl_absorption.handling_s);
    let res = absorb_hcl(
        &gas_lot,
        &water_lot,
        HclAbsorptionSettings {
            inlet_temperature_k: 293.15,
            cooling_conductance_w_per_k: ua_w_per_k,
            contact_ntu: cfg.contact_ntu,
        },
        &elements,
    )
    .map_err(error)?;

    let rec_amt = Amounts::of(&res.recovered_acid).map_err(error)?;
    let h_kg = rec_amt.h_plus * h_m;
    let cl_kg = rec_amt.cl_minus * cl_m;
    let rec_w_kg = rec_amt.water * h2o_m;
    let rec_stock = kg_stock([
        (Chemical::new("H+", Phase::Aqueous)?, h_kg),
        (Chemical::new("Cl-", Phase::Aqueous)?, cl_kg),
        (Chemical::new("H2O", Phase::Liquid)?, rec_w_kg),
    ])?;

    let mut lot_components = Vec::new();
    let ug_mass = |s: &Stock, c: &Chemical| s.entries().get(c).map_or(0.0, |v| v.0 as f64 / 1e9);
    let h_q = ug_mass(&rec_stock, &Chemical::new("H+", Phase::Aqueous)?);
    let cl_q = ug_mass(&rec_stock, &Chemical::new("Cl-", Phase::Aqueous)?);
    let w_q = ug_mass(&rec_stock, &Chemical::new("H2O", Phase::Liquid)?);
    if w_q > 0.0 {
        lot_components.push(Component::Chemical {
            record: MATERIAL_WATER.into(),
            formula: "H2O".into(),
            phase: "l".into(),
            mol: w_q / h2o_m,
        });
    }
    if h_q > 0.0 {
        lot_components.push(Component::Chemical {
            record: H_PLUS_RECORD.into(),
            formula: "H+".into(),
            phase: "aq".into(),
            mol: h_q / h_m,
        });
    }
    if cl_q > 0.0 {
        lot_components.push(Component::Chemical {
            record: CL_MINUS_RECORD.into(),
            formula: "Cl-".into(),
            phase: "aq".into(),
            mol: cl_q / cl_m,
        });
    }
    let rec_lot = Lot::new(
        MATERIAL_HYDROCHLORIC_ACID,
        "leblanc-hcl-absorber",
        lot_components,
    );

    let res_amt = Amounts::of(&res.residual_gas).map_err(error)?;
    let res_stock = kg_stock([
        (hcl_chem.clone(), res_amt.hcl_gas * hcl_m),
        (h2o_gas_chem, res_amt.steam * h2o_m),
    ])?;

    let out_ug =
        i128::try_from(mass(&rec_stock)?.saturating_add(mass(&res_stock)?)).map_err(error)?;
    let in_ug = i128::try_from(mass(gas_stock)?.saturating_add(absorbent_h2o_ug)).map_err(error)?;
    let rounding_ug = out_ug - in_ug;

    let res_hcl_kg = res_stock
        .entries()
        .get(&hcl_chem)
        .map_or(0.0, |m| m.0 as f64 / 1e9);
    absorber.last_recovered_kg_per_day = mass(&rec_stock)? as f64 / 1e9;
    absorber.last_hcl_mass_fraction = res.recovered_hcl_mass_fraction;
    absorber.last_emitted_hcl_kg_per_day = res_hcl_kg;
    absorber.last_recovery_fraction = if gas_hcl_kg > 0.0 {
        (1.0 - res_hcl_kg / gas_hcl_kg).clamp(0.0, 1.0)
    } else {
        res.contact_transfer_fraction
    };

    Ok(AbsorbedHclOutcome {
        recovered: (mass(&rec_stock)? > 0).then_some((rec_stock, rec_lot)),
        residual: res_stock,
        rounding_ug,
    })
}

fn material_price(m: Material, c: &Costs) -> f64 {
    match m {
        Material::Salt => c.salt_per_kg,
        Material::Brine => c.water_per_kg,
        Material::Limestone => c.limestone_per_kg,
        Material::ReducingCarbon | Material::FuelCarbon => c.carbon_per_kg,
        Material::Water => c.water_per_kg,
        Material::SulfuricAcid => c.sulfuric_acid_per_kg,
        Material::Sulfur => c.sulfur_per_kg,
        Material::Ammonia => c.ammonia_per_kg,
        Material::CarbonDioxide => c.co2_per_kg,
        Material::Pyrite => c.pyrite_per_kg,
        Material::Nitre => c.nitre_per_kg,
        _ => 0.0,
    }
}
fn disposal_cost(outputs: &BTreeMap<String, Stock>, c: &Costs) -> Result<u64> {
    let mut value = 0.0;
    for (port, s) in outputs {
        value += mass(s)? as f64 / 1e9
            * match port.as_str() {
                "product" | "hydrochloric-acid" => 0.0,
                "cas-residue" | "crystallizer-residue" => c.solid_waste_per_kg,
                // CH1b: pyrites cinder and nitre cake (solid waste).
                chemifacta_industry::lead_chamber::RESIDUE_PORT => c.solid_waste_per_kg,
                // SALT1b-2: gypsum sludge (solid), bittern and wash liquor.
                chemifacta_industry::saltworks::GYPSUM_PORT => c.solid_waste_per_kg,
                chemifacta_industry::saltworks::BITTERN_PORT
                | chemifacta_industry::saltworks::WASH_EFFLUENT_PORT => c.liquid_waste_per_kg,
                "cacl2-effluent" | "calciner-water" | "purification-sludge" => {
                    c.liquid_waste_per_kg
                }
                "hcl-emission" => c.hcl_emission_per_kg,
                _ => 0.0,
            };
    }
    charge_value(value)
}
fn purchase_cost(feed: &Feed, c: &Costs) -> Result<u64> {
    if feed.material == Material::Brine {
        let value = feed
            .daily_stock
            .entries()
            .iter()
            .map(|(chemical, m)| {
                m.0 as f64 / 1e9
                    * if chemical.formula() == "H2O" {
                        c.water_per_kg
                    } else {
                        c.brine_salt_per_kg
                    }
            })
            .sum();
        charge_value(value)
    } else {
        let price = feed
            .silver_per_kg
            .unwrap_or_else(|| material_price(feed.material, c));
        // SALT1b-2: the merchant's salt is paid by its whole (wet) lot.
        let lot = feed.merchant_lot.as_ref().unwrap_or(&feed.daily_stock);
        charge_value(mass(lot)? as f64 / 1e9 * price)
    }
}
/// The lot of a portion of the kept cinder (iron(III) oxide as hematite,
/// unburnt pyrite).
fn cinder_lot_of(portion: &Stock) -> Result<chemifacta_core::metallurgy::lot::Lot> {
    use chemifacta_core::metallurgy::{
        lot::{Component, Lot, species_molar_mass, species_molar_mass_formula},
        thermo::Species,
    };
    let elements = chemifacta_core::element::ElementTable::builtin().map_err(error)?;
    let mut components = Vec::new();
    for (c, m) in portion.entries() {
        let kg = m.0 as f64 / 1e9;
        components.push(match c.formula() {
            "Fe2O3" => Component::Phase {
                species: Species::Hematite,
                mol: kg / species_molar_mass(Species::Hematite, &elements).map_err(error)?,
            },
            "FeS2" => Component::Chemical {
                record: "species.legacy_071".into(),
                formula: "FeS2".into(),
                phase: "s".into(),
                mol: kg / species_molar_mass_formula("FeS2", &elements).map_err(error)?,
            },
            _ => return Err(error("cinder component")),
        });
    }
    Ok(Lot::new(
        "material.pyrite_cinder",
        "lead-chamber-cinder",
        components,
    ))
}
/// MET1b-2: depot cargo of the kept pyrites cinder.
pub const CINDER_CARGO: &str = "pyrites-cinder";
/// The cinder (iron(III) oxide and unburnt pyrite, solid) of a lead-chamber
/// residue, and the rest of it (nitre cake, unburnt sulfur).
pub fn split_cinder(stock: &Stock) -> Result<(Stock, Stock)> {
    let mut cinder = Stock::default();
    let mut rest = Stock::default();
    for (c, m) in stock.entries() {
        let part = Stock::new([(c.clone(), *m)])?;
        if c.phase() == Phase::Solid && (c.formula() == "Fe2O3" || c.formula() == "FeS2") {
            merge(&mut cinder, &part)?;
        } else {
            merge(&mut rest, &part)?;
        }
    }
    Ok((cinder, rest))
}
fn split_water_bystanders(water_stock: &Stock) -> Result<(u128, Option<Stock>)> {
    let h2o = Chemical::new("H2O", Phase::Liquid)?;
    let mut h2o_ug = 0u128;
    let mut bystander_entries = Vec::new();
    for (c, m) in water_stock.entries() {
        if *c == h2o {
            h2o_ug += m.0;
        } else {
            bystander_entries.push((c.clone(), *m));
        }
    }
    let bystander = (!bystander_entries.is_empty())
        .then(|| Stock::new(bystander_entries))
        .transpose()?;
    Ok((h2o_ug, bystander))
}
fn operation_charges_for(
    f: &Factory,
    c: &Costs,
    hcl_emission_override: Option<&Stock>,
) -> Result<Vec<(LedgerCategory, u64, String)>> {
    let mut outputs = f.outputs.clone();
    if f.keep_cinder
        && let Some(residue) = outputs.get_mut(chemifacta_industry::lead_chamber::RESIDUE_PORT)
    {
        *residue = split_cinder(residue)?.1;
    }
    if let Some(residual_hcl) = hcl_emission_override {
        outputs.insert("hcl-emission".into(), residual_hcl.clone());
    }
    Ok(vec![(
        LedgerCategory::Disposal,
        disposal_cost(&outputs, c)?,
        crate::saved::method(f.method).into(),
    )])
}

/// Canonical sub-archives are nested JSON. Accept M14 JSON strings and its first development
/// wrapper (byte arrays) without resetting any physical state.
#[derive(Deserialize)]
#[serde(untagged)]
enum ArchivedJson {
    Text(String),
    LegacyBytes(Vec<u8>),
    Object(serde_json::Value),
}
impl ArchivedJson {
    fn bytes(self) -> Vec<u8> {
        match self {
            Self::Text(s) => s.into_bytes(),
            Self::LegacyBytes(b) => b,
            Self::Object(value) => serde_json::to_vec(&value).expect("JSON value"),
        }
    }
}
thread_local! {
    /// Set only inside `save_json_legacy` on this thread.
    static LEGACY_ENVIRONMENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
mod environment_save {
    use super::*;
    pub fn serialize<S: serde::Serializer>(
        s: &Environment,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        let bytes = if LEGACY_ENVIRONMENT.with(std::cell::Cell::get) {
            s.save_json_v2()
        } else {
            s.save_json()
        };
        let value: serde_json::Value =
            serde_json::from_slice(&bytes.map_err(serde::ser::Error::custom)?)
                .map_err(serde::ser::Error::custom)?;
        value.serialize(serializer)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> std::result::Result<Environment, D::Error> {
        Environment::load_json(&ArchivedJson::deserialize(d)?.bytes())
            .map_err(serde::de::Error::custom)
    }
}
mod logistics_save {
    use super::*;
    pub fn serialize<S: serde::Serializer>(
        s: &LogisticsState,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        let value: serde_json::Value =
            serde_json::from_slice(&s.save_json().map_err(serde::ser::Error::custom)?)
                .map_err(serde::ser::Error::custom)?;
        value.serialize(serializer)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> std::result::Result<LogisticsState, D::Error> {
        LogisticsState::load_json(&ArchivedJson::deserialize(d)?.bytes())
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod integration_boundaries {
    use super::*;
    #[test]
    fn procurement_preview_preserves_environment_overflow_refusal() {
        use chemifacta_environment::{AirModel, WaterKind, WaterNode};
        let environment = Environment::new(
            0,
            vec![WaterNode {
                id: 1,
                position: Point { x_m: 0, z_m: 0 },
                downstream: None,
                kind: WaterKind::Reach,
                stock: Stock::new([
                    (
                        Chemical::new("H2O", Phase::Liquid).unwrap(),
                        Micrograms(1_000_000_000),
                    ),
                    (
                        Chemical::new("CaS", Phase::Solid).unwrap(),
                        Micrograms(u128::MAX / 2),
                    ),
                ])
                .unwrap(),
                annual_input: Stock::default(),
            }],
            vec![],
            vec![],
            vec![],
            AirModel::bundled().unwrap(),
        )
        .unwrap();
        assert!(matches!(
            preview_water(&environment, 1, 1),
            Err(RegionalError::Environment(
                chemifacta_environment::Error::Overflow
            ))
        ));
        let mut original = environment.clone();
        assert!(matches!(
            original.extract_water(1, 1),
            Err(chemifacta_environment::Error::Overflow)
        ));
        assert_eq!(original, environment);
    }
    /// OPS1: a lake is an intake only while it is fresh. Region 1's salt lake
    /// is a choice only under a (made-up) limit above its salinity, with the
    /// natural inflow as its flow and the region's lake node as its source.
    #[test]
    fn a_lake_is_an_intake_only_while_fresh() {
        let mut region = chemifacta_world::Region::generate(0x4348454d).unwrap();
        for report in chemifacta_industry::scenario::fully_surveyed_knowledge(&region)
            .unwrap()
            .reports()
        {
            region.apply_survey(report.clone()).unwrap();
        }
        let runtime = RegionalIndustry::new(&mut region).unwrap();
        let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
        let shore = *topology.shores.values().next().unwrap();
        // T1b.1: the factory stands at the shore's site, 1 m above the
        // water; the lake intake stays at the shore point.
        let site = *topology.shore_sites.values().next().unwrap();
        assert_ne!(site, shore);
        let quote = runtime
            .quote_build_scaled(
                &region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.25,
            )
            .unwrap();
        // The water's edge itself is refused.
        assert!(matches!(
            runtime.quote_build_scaled(
                &region,
                shore,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.25,
            ),
            Err(RegionalError::SiteTooLow)
        ));
        let lake = runtime.environment().lake_node().unwrap();
        let salinity =
            dissolved_mg_per_kg(&runtime.environment().water_nodes()[&lake].stock).unwrap();
        let bundled = OperationSettings::bundled().unwrap();
        assert!(salinity > bundled.fresh_water_max_dissolved_mg_per_kg);
        assert!(
            quote
                .intakes
                .iter()
                .all(|o| o.kind == WaterSourceKind::River
                    && o.dissolved_mg_per_kg <= bundled.fresh_water_max_dissolved_mg_per_kg)
        );
        let permissive = OperationSettings {
            fresh_water_max_dissolved_mg_per_kg: salinity,
            ..bundled.clone()
        };
        let options = runtime
            .water_intakes_with(&region, &topology, site, &quote.feeds, &permissive)
            .unwrap();
        let option = options
            .iter()
            .find(|o| o.kind == WaterSourceKind::Lake)
            .unwrap();
        assert_eq!((option.node, option.water_node), (shore, lake));
        // The cart road from the site down to the shore point.
        assert!(option.distance_km > 0.0 && option.distance_km < 2.0);
        let inflow: u128 = runtime
            .environment()
            .water_nodes()
            .values()
            .filter(|n| n.downstream == Some(lake))
            .filter_map(|n| runtime.environment().reach_holdup(n.id))
            .map(|h| h.0)
            .sum();
        assert_eq!(
            option.flow_liters_per_day,
            u64::try_from(inflow / 1_000_000_000).unwrap()
        );
        assert_eq!(
            intake_terminal(&region, option).unwrap().origin,
            Origin::Lake(region.truth().lakes()[0].id)
        );
    }
    #[test]
    fn cached_process_invalidates_settings_method_and_invalid_input() {
        let model = process_model().unwrap();
        let mut factory = Factory {
            brine_purification: None,
            purification_installation: None,
            id: 1,
            site: NodeId(1),
            position: Position { x_m: 0, z_m: 0 },
            method: FactoryMethod::Ammonia,
            start_day: 1,
            status: FactoryStatus::Stopped,
            waiting_days: 0,
            product_kg_per_day: CapacitySettings::bundled()
                .unwrap()
                .evaluate(
                    model,
                    SodaRoute::Solvay,
                    &SodaSettings::default(),
                    FactorySize::Pilot,
                )
                .unwrap()
                .product_kg_per_day,
            size: FactorySize::Pilot,
            capacity_factor: 1.0,
            capacity: CapacitySettings::bundled()
                .unwrap()
                .evaluate(
                    model,
                    SodaRoute::Solvay,
                    &SodaSettings::default(),
                    FactorySize::Pilot,
                )
                .unwrap(),
            crew_per_shift: 2,
            shifts_per_day: 3,
            crew_count: 6,
            operating_silver_per_day: 0,
            feeds: vec![],
            outputs: BTreeMap::new(),
            byproducts: Stock::default(),
            keep_cinder: false,
            ammonia_nox: false,
            gas_fed: false,
            produced_days: 0,
            enabled: true,
            settings: stored(&SodaSettings::default()),
            ammonia_recovery_conditions: None,
            equipment_count: 0,
            crew_ready_day: None,
            lead_chamber: None,
            merchant_last: BTreeMap::new(),
            ammonia_makeup: None,
            saltworks: None,
            salt_feed: None,
            hcl_absorber: None,
            damaged: None,
            process_cache: ProcessCache::default(),
        };
        let first = factory.process().unwrap();
        assert!(std::sync::Arc::ptr_eq(&first, &factory.process().unwrap()));
        factory.settings[4] = 0.8;
        let changed = factory.process().unwrap();
        assert!(!std::sync::Arc::ptr_eq(&first, &changed));
        // PROC1: the engine steam sets this boiler, so fuel (air) no longer follows recovery.
        assert_ne!(first.incoming, changed.incoming);
        factory.process_cache = ProcessCache::default();
        let fresh = factory.process().unwrap();
        assert_eq!(changed.incoming, fresh.incoming);
        assert_eq!(changed.external_inputs, fresh.external_inputs);
        assert_eq!(
            changed.heat_gj_per_day.to_bits(),
            fresh.heat_gj_per_day.to_bits()
        );
        factory.size = FactorySize::Industry;
        let resized = factory.process().unwrap();
        assert!(!std::sync::Arc::ptr_eq(&fresh, &resized));
        factory.capacity_factor = 0.5;
        let rerated = factory.process().unwrap();
        assert!(!std::sync::Arc::ptr_eq(&resized, &rerated));
        factory.product_kg_per_day *= 2.0;
        let doubled = factory.process().unwrap();
        assert!(!std::sync::Arc::ptr_eq(&rerated, &doubled));
        assert!(
            (mass(&doubled.incoming).unwrap() as f64 / mass(&resized.incoming).unwrap() as f64
                - 2.0)
                .abs()
                < 1e-8
        );
        assert_eq!(doubled.heat_gj_per_day, resized.heat_gj_per_day * 2.0);
        factory.method = FactoryMethod::Sulfate;
        let sulfate = factory.process().unwrap();
        assert!(!std::sync::Arc::ptr_eq(&fresh, &sulfate));
        assert_ne!(fresh.incoming, sulfate.incoming);
        factory.settings[4] = f64::NAN;
        assert!(factory.process().is_err());
        factory.settings[4] = 0.98;
        factory.method = FactoryMethod::Ammonia;
        factory.ammonia_recovery_conditions = Some(RecoveryConditions::default());
        let conditions = factory.process().unwrap();
        assert!(!std::sync::Arc::ptr_eq(&conditions, &fresh));
        assert!(std::sync::Arc::ptr_eq(
            &conditions,
            &factory.process().unwrap()
        ));
        factory.ammonia_recovery_conditions = Some(RecoveryConditions::improved());
        let improved = factory.process().unwrap();
        assert!(!std::sync::Arc::ptr_eq(&conditions, &improved));
        assert_ne!(conditions.incoming, improved.incoming);
        factory
            .ammonia_recovery_conditions
            .as_mut()
            .unwrap()
            .temperature_k = 500.0;
        assert!(factory.process().is_err());
    }
    #[test]
    fn archive_wrapper_keeps_legacy_bytes() {
        let canonical = br#"{"version":1}"#;
        let text = serde_json::to_vec(std::str::from_utf8(canonical).unwrap()).unwrap();
        let legacy = serde_json::to_vec(&canonical.to_vec()).unwrap();
        assert_eq!(
            serde_json::from_slice::<ArchivedJson>(&text)
                .unwrap()
                .bytes(),
            canonical
        );
        assert_eq!(
            serde_json::from_slice::<ArchivedJson>(&legacy)
                .unwrap()
                .bytes(),
            canonical
        );
    }
    #[test]
    fn prestocked_industry_train_keeps_mass_staffing_and_cold_save_consistent() {
        // Isolated runtime fixture: standard regional roads cannot supply an
        // INDUSTRY train. Seed three explicitly accounted external feed lots
        // so this tests production, not fictitious freight capacity/financing.
        let mut region = Region::generate(0x4348454d).unwrap();
        for report in chemifacta_industry::scenario::fully_surveyed_knowledge(&region)
            .unwrap()
            .reports()
        {
            region.apply_survey(report.clone()).unwrap();
        }
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let site = runtime
            .logistics
            .network()
            .nodes()
            .values()
            .find(|n| n.position == region.truth().cities()[0].position)
            .unwrap()
            .id;
        let mut account = Economy::new(17).unwrap();
        account
            .credit(LedgerCategory::Sale, 1_000_000_000, "capacity test capital")
            .unwrap();
        let settings = SodaSettings {
            ammonia_recovery: 0.995,
            ..Default::default()
        };
        let id = runtime
            .build(
                &mut region,
                site,
                SodaRoute::Solvay,
                settings.clone(),
                &mut account,
            )
            .unwrap();
        let model = process_model().unwrap();
        // The real source composition adds the PROC5 settler/reagent feeds.
        // Resize that same chemistry, rather than replacing its capacity with
        // a pure-NaCl analytical train while retaining impurity feed ports.
        let settings = runtime.factories[&id].soda_settings();
        let capacity_settings = CapacitySettings::bundled().unwrap();
        let pilot = capacity_settings
            .evaluate(model, SodaRoute::Solvay, &settings, FactorySize::Pilot)
            .unwrap();
        let capacity = capacity_settings
            .evaluate(model, SodaRoute::Solvay, &settings, FactorySize::Industry)
            .unwrap();
        let plan = ProcessPlan::solve(model, SodaRoute::Solvay, settings).unwrap();
        let f = runtime.factories.get_mut(&id).unwrap();
        f.size = FactorySize::Industry;
        f.product_kg_per_day = capacity.product_kg_per_day;
        f.capacity = capacity;
        let old_construction = f.construction_silver().unwrap();
        let construction = construction_silver(
            model,
            SodaRoute::Solvay,
            &f.soda_settings(),
            f.size,
            f.capacity_factor,
            f.capacity.purification_equipment.as_ref(),
            f.capacity
                .direct_heat_equipment
                .as_deref()
                .unwrap_or_default(),
        )
        .unwrap();
        f.purification_installation = PurificationInstallation::bought(&f.capacity, construction);
        account
            .expense(
                LedgerCategory::Construction,
                construction - old_construction,
                "capacity test INDUSTRY installation",
            )
            .unwrap();
        // BAL6 P6: the INDUSTRY crew of the rating (100 x the PILOT one).
        let crew = capacity_settings
            .crew_scaled(
                model,
                SodaRoute::Solvay,
                &f.soda_settings(),
                FactorySize::Industry,
                1.0,
                &f.capacity,
            )
            .unwrap();
        f.crew_per_shift = crew.crew_per_shift;
        f.shifts_per_day = crew.shifts_per_day;
        f.crew_count = crew.crew_count().unwrap();
        // Staffing scales with the actual train's rating, including the
        // PROC5 residence limit; the old pure-brine count was 690.
        let expected_crew = (capacity_settings.pilot.crew_per_shift as f64 * f.product_kg_per_day
            / pilot.product_kg_per_day)
            .round() as u64
            * capacity_settings.industry.shifts_per_day;
        assert_eq!(f.crew_count, expected_crew);
        f.outputs.clear();
        for load in &plan.metrics.location_loads {
            let stock = load_stock(load, f.product_kg_per_day).unwrap();
            if mass(&stock).unwrap() == 0 {
                continue;
            }
            if !load.incoming {
                f.outputs.insert(load.port.clone(), stock);
            } else if load.transport_required {
                let feed = f
                    .feeds
                    .iter_mut()
                    .find(|feed| feed.port == load.port)
                    .unwrap();
                feed.daily_stock = stock;
                feed.route.request.amount =
                    FreightGrams(mass(&feed.daily_stock).unwrap().div_ceil(1_000_000) as u64);
                for _ in 0..3 {
                    merge(&mut feed.stock, &feed.daily_stock).unwrap();
                    merge(&mut runtime.external_inputs, &feed.daily_stock).unwrap();
                }
            }
        }
        runtime.validate(&region).unwrap();
        let mut corrupt = runtime.clone();
        merge(
            corrupt
                .factories
                .get_mut(&id)
                .unwrap()
                .outputs
                .get_mut("product")
                .unwrap(),
            &Stock::new([(
                Chemical::new("Na2CO3", Phase::Solid).unwrap(),
                Micrograms(1_000_000),
            )])
            .unwrap(),
        )
        .unwrap();
        let mut corrupt_world = region.clone();
        let mut corrupt_account = account.clone();
        let before = (
            corrupt.clone(),
            corrupt_world.clone(),
            corrupt_account.clone(),
        );
        let rejected = corrupt
            .advance_day_with_equipment(&mut corrupt_world, &mut corrupt_account, 11)
            .unwrap_err();
        assert!(
            rejected
                .to_string()
                .contains("solver residual/boundary quantization")
        );
        assert_eq!(before, (corrupt, corrupt_world, corrupt_account));
        let report = runtime
            .advance_day_with_equipment(&mut region, &mut account, 11)
            .unwrap();
        assert_eq!(report.produced, vec![id]);
        assert_eq!(
            report.economy.labor_cost,
            account.labor_quote(expected_crew + 11).unwrap()
        );
        assert_eq!(
            runtime.warehouse[&id],
            runtime.factories[&id].outputs["product"]
        );
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
        let mut restored =
            RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
        let mut other_world = region.clone();
        let mut other_account = account.clone();
        runtime
            .advance_day_with_equipment(&mut region, &mut account, 11)
            .unwrap();
        restored
            .advance_day_with_equipment(&mut other_world, &mut other_account, 11)
            .unwrap();
        assert_eq!(runtime, restored);
        assert_eq!(region, other_world);
        assert_eq!(account, other_account);
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
    }
    #[test]
    fn long_transit_survives_new_survey_second_build_and_save() {
        let mut region = Region::generate(0x4348454d).unwrap();
        let sulfur = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.mineral == chemifacta_world::Mineral::NativeSulfur)
            .unwrap()
            .id;
        let reports = chemifacta_industry::scenario::fully_surveyed_knowledge(&region)
            .unwrap()
            .reports()
            .to_vec();
        let late = reports
            .iter()
            .find(|r| r.target == chemifacta_world::SurveyTarget::Deposit(sulfur))
            .unwrap()
            .clone();
        for r in reports {
            if r.id != late.id {
                region.apply_survey(r).unwrap();
            }
        }
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let mut catalog = runtime.logistics.catalog().clone();
        for mode in &mut catalog.modes {
            mode.speed_m_per_hour = 500;
        }
        runtime.logistics =
            LogisticsState::new(catalog, runtime.logistics.network().clone()).unwrap();
        let city = region.truth().cities()[0].position;
        let site = runtime
            .logistics
            .network()
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        let mut account = Economy::new(10).unwrap();
        account.borrow("medium").unwrap();
        account.borrow("large").unwrap();
        runtime
            .build(
                &mut region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                &mut account,
            )
            .unwrap();
        runtime.advance_day(&mut region, &mut account).unwrap();
        assert!(!runtime.transit.is_empty());
        assert!(runtime.conservation_audit(&region).unwrap().balanced);
        region.apply_survey(late).unwrap();
        runtime
            .build(
                &mut region,
                site,
                SodaRoute::Leblanc,
                SodaSettings::default(),
                &mut account,
            )
            .unwrap();
        let restored = RegionalIndustry::load_json(&runtime.save_json().unwrap(), &region).unwrap();
        assert_eq!(runtime, restored);
        let mut other = restored;
        let mut world = region.clone();
        let mut money = account.clone();
        for _ in 0..5 {
            runtime.advance_day(&mut region, &mut account).unwrap();
            other.advance_day(&mut world, &mut money).unwrap();
        }
        assert_eq!(runtime, other);
        assert_eq!(region, world);
        assert_eq!(account, money);
    }

    #[test]
    fn purification_quote_and_build_forward_settings_and_reject_leblanc() {
        let mut region = Region::generate(0x4348454d).unwrap();
        for report in chemifacta_industry::scenario::fully_surveyed_knowledge(&region)
            .unwrap()
            .reports()
        {
            region.apply_survey(report.clone()).unwrap();
        }
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let city = region.truth().cities()[0].position;
        let site = runtime
            .logistics
            .network()
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;
        let mut account = Economy::new(10).unwrap();
        account.borrow("medium").unwrap();
        account.borrow("large").unwrap();

        let defaults = PurificationSettings::bundled().unwrap();
        let mut custom = defaults;
        custom.lime_stoichiometric_ratio = 1.25;
        custom.soda_stoichiometric_ratio = 1.15;
        custom.settling_time_s = 43200.0;

        let mut bypass = defaults;
        bypass.method = chemifacta_core::brine_purification::PurificationMethod::Bypass;

        assert!(
            runtime
                .quote_build_with_purification(
                    &region,
                    site,
                    SodaRoute::Leblanc,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    1.0,
                    None,
                    Some(custom),
                )
                .is_err()
        );

        let custom_quote = runtime
            .quote_build_with_purification(
                &region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(custom),
            )
            .unwrap();
        let bypass_quote = runtime
            .quote_build_with_purification(
                &region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(bypass),
            )
            .unwrap();
        assert_eq!(
            custom_quote
                .settings
                .brine_purification
                .as_ref()
                .unwrap()
                .conditions,
            custom
        );
        assert_eq!(
            bypass_quote
                .settings
                .brine_purification
                .as_ref()
                .unwrap()
                .conditions,
            bypass
        );
        assert!(custom_quote.construction_silver > bypass_quote.construction_silver);

        let custom_id = runtime
            .build_with_purification_in(
                &mut region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(custom),
                &mut account,
                crate::LedgerRegion::HOME,
            )
            .unwrap();
        let bypass_id = runtime
            .build_with_purification_in(
                &mut region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(bypass),
                &mut account,
                crate::LedgerRegion::HOME,
            )
            .unwrap();
        assert_eq!(
            runtime.factories()[&custom_id]
                .brine_purification
                .as_ref()
                .unwrap()
                .conditions,
            custom
        );
        assert_eq!(
            runtime.factories()[&bypass_id]
                .brine_purification
                .as_ref()
                .unwrap()
                .conditions,
            bypass
        );

        let plateau_cfg = chemifacta_world::GenerationConfig {
            kind: chemifacta_world::RegionKind::AridPlateau,
            ..chemifacta_world::GenerationConfig::bundled().unwrap()
        };
        let mut plateau = Region::generate_with(0x504c4154, &plateau_cfg).unwrap();
        for report in chemifacta_industry::scenario::fully_surveyed_knowledge(&plateau)
            .unwrap()
            .reports()
        {
            plateau.apply_survey(report.clone()).unwrap();
        }
        let plateau_runtime = RegionalIndustry::new(&mut plateau).unwrap();
        let mut plateau_settings = SodaSettings::default();
        plateau_runtime
            .apply_purification(
                &plateau,
                SodaRoute::Solvay,
                &mut plateau_settings,
                Some(custom),
            )
            .unwrap();
        // SALT1b-2 (decision 4b): an arid-plateau region purifies its lake's
        // drawable brine like the other regions (the boundary liquor; the
        // partitioned case: tests/all/salt1b2.rs).
        assert_eq!(
            plateau_settings.brine_purification.unwrap(),
            plateau_runtime
                .source_brine_design_with(&plateau, custom)
                .unwrap()
        );
    }

    #[test]
    fn loc2_quote_build_known_uses_analysed_brine_and_never_reads_truth() {
        use chemifacta_world::{
            Estimate, Measurement, Property, SurfaceObservation, SurveyArea, SurveyId, SurveyMethod,
        };

        let mut region = Region::generate(0x4348454d).unwrap();
        for report in chemifacta_industry::scenario::fully_surveyed_knowledge(&region)
            .unwrap()
            .reports()
        {
            region.apply_survey(report.clone()).unwrap();
        }
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let city = region.truth().cities()[0].position;
        let site = runtime
            .logistics
            .network()
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;

        let defaults = PurificationSettings::bundled().unwrap();
        let mut bypass = defaults;
        bypass.method = chemifacta_core::brine_purification::PurificationMethod::Bypass;

        // Without 4-salt analysis: both lime_soda and bypass are UnanalysedBrine,
        // while Leblanc stays Estimated and building Solvay still works from truth.
        for pur in [None, Some(defaults), Some(bypass)] {
            let q = runtime
                .quote_build_known(
                    &region,
                    site,
                    SodaRoute::Solvay,
                    SodaSettings::default(),
                    FactorySize::Pilot,
                    1.0,
                    None,
                    pur,
                )
                .unwrap();
            assert!(
                matches!(q, KnownFactoryQuote::UnanalysedBrine(_)),
                "expected unanalysed quote for {pur:?}"
            );
        }
        let leb = runtime
            .quote_build_known(
                &region,
                site,
                SodaRoute::Leblanc,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                None,
            )
            .unwrap();
        assert!(matches!(
            leb,
            KnownFactoryQuote::Estimated {
                brine_analysis_day: None,
                ..
            }
        ));

        let mut account = Economy::new(10).unwrap();
        account.borrow("medium").unwrap();
        account.borrow("large").unwrap();
        let (mut region_for_build, mut runtime_for_build) = (region.clone(), runtime.clone());
        let unanalysed_build_id = runtime_for_build
            .build_with_purification_in(
                &mut region_for_build,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(defaults),
                &mut account,
                crate::LedgerRegion::HOME,
            )
            .unwrap();
        assert_eq!(
            runtime_for_build.factories()[&unanalysed_build_id]
                .brine_purification
                .as_ref()
                .unwrap(),
            &runtime_for_build
                .source_brine_design_with(&region_for_build, defaults)
                .unwrap()
        );

        let lake_pos = region
            .truth()
            .terrain()
            .position(region.truth().lakes()[0].minimum)
            .unwrap();
        let next_id = region
            .knowledge()
            .reports()
            .iter()
            .map(|r| r.id.0)
            .max()
            .unwrap_or(0)
            + 1;
        let report_for = |id: u64, day: u64, mg_mgcl2: u64| SurveyReport {
            id: SurveyId(id),
            target: SurveyTarget::Lake(LakeId(1)),
            area: SurveyArea {
                center: lake_pos,
                radius_m: 0,
            },
            day,
            method: SurveyMethod::SampleAnalysis,
            surface: Some(SurfaceObservation::Water),
            measurements: [
                (Substance::NaCl, 100_000),
                (Substance::MgCl2, mg_mgcl2),
                (Substance::CaCl2, 800),
                (Substance::Na2SO4, 300),
            ]
            .into_iter()
            .map(|(s, v)| Measurement {
                property: Property::DissolvedComponentMgPerWaterLiter(s),
                estimate: Estimate {
                    value: v,
                    absolute_uncertainty: 50,
                },
            })
            .collect(),
        };
        for _ in 0..5 {
            runtime.advance_day(&mut region, &mut account).unwrap();
        }
        region.apply_survey(report_for(next_id, 2, 1_500)).unwrap();
        region
            .apply_survey(report_for(next_id + 1, 5, 4_500))
            .unwrap();

        let q_analysed = runtime
            .quote_build_known(
                &region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(defaults),
            )
            .unwrap();
        let KnownFactoryQuote::Estimated {
            quote: q_est,
            brine_analysis_day,
        } = &q_analysed
        else {
            panic!("expected estimated quote after analysis");
        };
        assert_eq!(*brine_analysis_day, Some(5));
        assert!(
            (q_est
                .settings
                .brine_purification
                .as_ref()
                .unwrap()
                .impurities_kg_per_kg_nacl["MgCl2"]
                - 0.045)
                .abs()
                < 1e-12
        );

        // Mutate true lake stock while keeping identical PlayerKnowledge:
        // quote_build_known stays identical bit-for-bit, whereas build changes.
        let fresh_mut = Region::generate(0x4348454d).unwrap();
        let mut raw_region: serde_json::Value =
            serde_json::from_slice(&fresh_mut.save_json().unwrap()).unwrap();
        let old_mg = raw_region["region"]["truth"]["lakes"][0]["stock"]["salts"]["MgCl2"]
            .as_u64()
            .unwrap_or(0);
        let new_mg = old_mg.saturating_mul(3).max(50_000_000_000);
        raw_region["region"]["truth"]["lakes"][0]["stock"]["salts"]["MgCl2"] =
            serde_json::json!(new_mg);
        let init_mg = raw_region["region"]["truth"]["lakes"][0]["initial_stock"]["salts"]["MgCl2"]
            .as_u64()
            .unwrap_or(0);
        raw_region["region"]["truth"]["lakes"][0]["initial_stock"]["salts"]["MgCl2"] =
            serde_json::json!(init_mg + (new_mg - old_mg));
        let mut mutated_region =
            Region::load_json(&serde_json::to_vec(&raw_region).unwrap()).unwrap();
        let mut mutated_runtime = RegionalIndustry::new(&mut mutated_region).unwrap();
        let mut mutated_account = Economy::new(10).unwrap();
        for _ in 0..5 {
            mutated_runtime
                .advance_day(&mut mutated_region, &mut mutated_account)
                .unwrap();
        }
        for report in region.knowledge().reports() {
            mutated_region.apply_survey(report.clone()).unwrap();
        }
        let q_mutated = mutated_runtime
            .quote_build_known(
                &mutated_region,
                site,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(defaults),
            )
            .unwrap();
        assert_eq!(q_analysed, q_mutated);
        assert_ne!(
            runtime.source_brine_design_with(&region, defaults).unwrap(),
            mutated_runtime
                .source_brine_design_with(&mutated_region, defaults)
                .unwrap()
        );

        // Region 6 (AridPlateau) skips brine purification/analysis completely
        // (proceeding directly to process demand checks rather than UnanalysedBrine).
        let plateau_cfg = chemifacta_world::GenerationConfig {
            kind: chemifacta_world::RegionKind::AridPlateau,
            ..chemifacta_world::GenerationConfig::bundled().unwrap()
        };
        let mut plateau = Region::generate_with(0x504c4154, &plateau_cfg).unwrap();
        for report in chemifacta_industry::scenario::fully_surveyed_knowledge(&plateau)
            .unwrap()
            .reports()
        {
            plateau.apply_survey(report.clone()).unwrap();
        }
        let plateau_runtime = RegionalIndustry::new(&mut plateau).unwrap();
        let plateau_city = plateau.truth().cities()[0].position;
        let plateau_site = plateau_runtime
            .logistics
            .network()
            .nodes()
            .values()
            .find(|n| n.position == plateau_city)
            .unwrap()
            .id;
        let plateau_known = plateau_runtime.quote_build_known(
            &plateau,
            plateau_site,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
            None,
            Some(defaults),
        );
        let plateau_direct = plateau_runtime.quote_build_with_purification(
            &plateau,
            plateau_site,
            SodaRoute::Solvay,
            SodaSettings::default(),
            FactorySize::Pilot,
            1.0,
            None,
            Some(defaults),
        );
        assert_eq!(
            plateau_known.unwrap_err().to_string(),
            plateau_direct.unwrap_err().to_string()
        );
    }

    #[test]
    fn loc2_saltworks_uses_analyzed_brine_and_dissolved_salt_quotes_unanalysed() {
        use chemifacta_industry::scenario::fully_surveyed_knowledge;
        use chemifacta_world::{
            Estimate, Measurement, Property, Substance, SurveyReport, SurveyTarget,
        };

        let mut region = Region::generate(0x4348454d).unwrap();
        let full = fully_surveyed_knowledge(&region).unwrap();
        for report in full.reports() {
            if report
                .measurements
                .iter()
                .any(|m| matches!(m.property, Property::DissolvedComponentMgPerWaterLiter(_)))
            {
                let mut filtered = report.clone();
                filtered.measurements.retain(|m| {
                    !matches!(m.property, Property::DissolvedComponentMgPerWaterLiter(_))
                });
                if !filtered.measurements.is_empty() {
                    region.apply_survey(filtered).unwrap();
                }
            } else {
                region.apply_survey(report.clone()).unwrap();
            }
        }
        let mut runtime = RegionalIndustry::new(&mut region).unwrap();
        let city = region.truth().cities()[0].position;
        let shore = runtime
            .logistics
            .network()
            .nodes()
            .values()
            .find(|n| n.position == city)
            .unwrap()
            .id;

        // 1. Unanalyzed brine: comparison returns candidates with estimate: None;
        //    quote returns UnanalysedBrine; dissolved_salt still returns Estimated!
        let conds = SaltworksConditions {
            solar_fraction: 0.5,
            ..SaltworksConditions::traditional()
        };
        let cmp_unanalysed = runtime.compare_saltworks_sites(&region, conds).unwrap();
        assert!(cmp_unanalysed.brine_analysis_day.is_none());
        assert!(!cmp_unanalysed.sites.is_empty());
        assert!(cmp_unanalysed.sites.iter().all(|s| s.estimate.is_none()));

        let q_sw_unanalysed = runtime
            .quote_saltworks_known(&region, shore, conds, FactorySize::Pilot, 1.0, None)
            .unwrap();
        assert!(matches!(
            q_sw_unanalysed,
            KnownFactoryQuote::UnanalysedBrine(ref u)
                if u.method == FactoryMethod::Saltworks && u.feeds.is_empty()
        ));

        let pur_defaults = PurificationSettings::bundled().unwrap();
        let q_dissolved = runtime
            .quote_build_known_with_salt(
                &region,
                shore,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                1.0,
                None,
                Some(pur_defaults),
                true,
                None,
            )
            .unwrap();
        assert!(matches!(q_dissolved, KnownFactoryQuote::Estimated { .. }));

        // Building Solvay with dissolved_salt = true sets dissolved_salt on the built factory.
        let mut account = Economy::new(10).unwrap();
        account.borrow("medium").unwrap();
        account.borrow("large").unwrap();
        let dissolved_id = runtime
            .build_with_purification_and_salt_in(
                &mut region,
                shore,
                SodaRoute::Solvay,
                SodaSettings::default(),
                FactorySize::Pilot,
                0.25,
                None,
                Some(pur_defaults),
                true,
                None,
                &mut account,
                crate::LedgerRegion::region(1),
            )
            .unwrap();
        assert!(
            runtime.factories()[&dissolved_id]
                .brine_purification
                .as_ref()
                .is_some_and(|p| p.dissolved_salt)
        );

        // 2. Apply analyzed 4-salt SurveyReport, then verify comparison/quote are
        //    blind to true lake mutations.
        let lake_id = region.truth().lakes()[0].id;
        let lake_pos = region
            .truth()
            .terrain()
            .position(region.truth().lakes()[0].minimum)
            .unwrap();
        let report = SurveyReport {
            id: chemifacta_world::SurveyId(9900),
            day: 0,
            target: SurveyTarget::Lake(lake_id),
            area: chemifacta_world::SurveyArea {
                center: lake_pos,
                radius_m: 0,
            },
            method: chemifacta_world::SurveyMethod::SampleAnalysis,
            surface: Some(chemifacta_world::SurfaceObservation::Water),
            measurements: [
                (Substance::NaCl, 180_000),
                (Substance::MgCl2, 8_100),
                (Substance::CaCl2, 900),
                (Substance::Na2SO4, 1_800),
            ]
            .into_iter()
            .map(|(s, value)| Measurement {
                property: Property::DissolvedComponentMgPerWaterLiter(s),
                estimate: Estimate {
                    value,
                    absolute_uncertainty: 50,
                },
            })
            .collect(),
        };
        region.apply_survey(report.clone()).unwrap();
        let cmp1 = runtime.compare_saltworks_sites(&region, conds).unwrap();
        assert_eq!(cmp1.brine_analysis_day, Some(0));
        assert!(
            cmp1.sites
                .iter()
                .all(|s| s.estimate.as_ref().is_some_and(|e| e.pond_area_m2 > 0.0))
        );
        let q1 = runtime
            .quote_saltworks_known(&region, shore, conds, FactorySize::Pilot, 1.0, None)
            .unwrap();

        let fresh_mut = Region::generate(0x4348454d).unwrap();
        let mut raw_region: serde_json::Value =
            serde_json::from_slice(&fresh_mut.save_json().unwrap()).unwrap();
        let old_na = raw_region["region"]["truth"]["lakes"][0]["stock"]["salts"]["NaCl"]
            .as_u64()
            .unwrap();
        let new_na = old_na / 2;
        raw_region["region"]["truth"]["lakes"][0]["stock"]["salts"]["NaCl"] =
            serde_json::json!(new_na);
        let init_na = raw_region["region"]["truth"]["lakes"][0]["initial_stock"]["salts"]["NaCl"]
            .as_u64()
            .unwrap();
        raw_region["region"]["truth"]["lakes"][0]["initial_stock"]["salts"]["NaCl"] =
            serde_json::json!(init_na - (old_na - new_na));
        let mut mutated = Region::load_json(&serde_json::to_vec(&raw_region).unwrap()).unwrap();
        let mutated_runtime = RegionalIndustry::new(&mut mutated).unwrap();
        for r in region.knowledge().reports() {
            mutated.apply_survey(r.clone()).unwrap();
        }
        let cmp2 = mutated_runtime
            .compare_saltworks_sites(&mutated, conds)
            .unwrap();
        let q2 = mutated_runtime
            .quote_saltworks_known(&mutated, shore, conds, FactorySize::Pilot, 1.0, None)
            .unwrap();
        assert_eq!(cmp1, cmp2);
        assert_eq!(q1, q2);

        // 3. NoSalt when analyzed NaCl is zero.
        let mut zero_report = report;
        zero_report.id = chemifacta_world::SurveyId(9901);
        zero_report.day = 0;
        zero_report.measurements[0].estimate.value = 0;
        region.apply_survey(zero_report).unwrap();
        assert!(matches!(
            runtime.compare_saltworks_sites(&region, conds),
            Err(RegionalError::NoSalt)
        ));
        assert!(matches!(
            runtime.quote_saltworks_known(&region, shore, conds, FactorySize::Pilot, 1.0, None),
            Err(RegionalError::NoSalt)
        ));
    }
}
