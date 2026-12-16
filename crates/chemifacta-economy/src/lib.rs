//! Sandbox finances and optional special orders, independent of Godot.
//! Serialize [`Economy`] only for backend saves; use [`Economy::player_view`]
//! for presentation. Saves contain submitted inventories and replay inputs.
//!
//! W4: the ledger keeps the last [`DETAIL_DAYS`] days as booked and merges
//! older entries into 30-day summary rows during the day update; the replay
//! log starts at a verified snapshot taken every [`SNAPSHOT_INTERVAL_DAYS`]
//! days (`docs/planet/W4-economy.md`).
#![forbid(unsafe_code)]

mod institution_name;
pub use institution_name::{DEFAULT_INSTITUTION_NAME, InstitutionName};
mod archive;
mod chunked;
mod ledger;
pub use ledger::DETAIL_DAYS;
mod config;
pub use config::*;
mod loan;
pub use loan::{LoanQuote, LoanRepaymentReport, LoanView};
mod export;
pub use export::{ExportProduct, ExportSettings, ExportView};
mod market;
pub mod regional;
pub mod research;
mod residual;
pub use residual::ResidualSettings;
mod econ4e;
mod new_method;
mod price_links;
pub use econ4e::{NewMethodView, PriceOrigin, price_origin_rows};
pub use new_method::{BasicIndex, NewMethodSettings, NewMethodWare};
pub use price_links::linked_price;
mod chemical_market;
pub use chemical_market::{
    ChemicalMarketSettings, ChemicalMarketView, ChemicalSettings, ChemicalView, MerchantBook,
    MerchantChemical, MerchantLot, NITRIC_COMPONENT, NitricView, bundled_nitric_settings,
};
mod copper_market;
mod copper_trade;
mod raw_sale;
pub use raw_sale::{RawGood, RawOffer, RawSaleState, RawSalesData, RawTerms, raw_sales_data};
mod precious_metals;
mod silver_trade;
pub use precious_metals::silver_parity_per_kg;
pub use silver_trade::{COMPONENT as SILVER_BULLION_SALE, MintSettings};
mod iron_market;
pub use copper_market::{COMPONENT as CEMENT_COPPER_SALE, CopperSaleSettings};
pub use copper_trade::{
    BLISTER_COMPONENT as BLISTER_COPPER_SALE, BlisterSaleSettings, BlisterTerms,
    COMPONENT as ANODE_SLIME_SALE, SlimeSaleSettings,
};
pub use iron_market::{COMPONENT as PIG_IRON, IncumbentBand, PigIronSettings, PigIronView};
mod ceramics_market;
pub use ceramics_market::{
    AVAILABLE_CHLORINE, GLASS, GlassGrade, GlassGradeSettings, LIME, SUGAR_PRICE_RATIO, Ware,
    WareSettings, WareView,
};
mod fertilizer_market;
pub use fertilizer_market::{
    FertilizerBuyOutcome, FertilizerFeedDelivery, FertilizerFeedstock, FertilizerMarketSettings,
    FertilizerMarketView, FertilizerQuote, GEOLOGY_KEYS, LotNutrientAssay, Nutrient,
    NutrientMarketView, RegionSoilProfile, lot_nutrients,
};
mod rubber_import;
pub use rubber_import::{RubberDelivery, RubberImport, RubberImportSettings};
mod animal_supply;
pub use animal_supply::{
    ANIMAL_SUPPLIES, AnimalDelivery, AnimalOrderState, AnimalRegionView, AnimalSettings,
    AnimalSupplyMarkets, AnimalSupplySettings, AnimalView, SUPPLY_BONE, SUPPLY_HIDE, SUPPLY_MEAT,
};
mod crop_supply;
pub use crop_supply::{
    CROP_GRAIN, CROP_ROOT, CROP_TUBER, CROPS, CropClimateTier, CropDelivery, CropRegionState,
    CropRegionView, CropSettings, CropState, CropSupplyMarkets, CropSupplySettings, CropView,
};
mod milk_supply;
pub use milk_supply::{
    MilkClimateTier, MilkDelivery, MilkRegionProfile, MilkRegionState, MilkRegionView,
    MilkSupplyMarkets, MilkSupplySettings,
};
mod soap_market;
pub use soap_market::{
    FeedBuyOutcome, Feedstock, FeedstockDelivery, SoapMarketSettings, SoapMarketView, SoapQuote,
};
pub mod saved;
use market::MarketState;
pub use market::{
    CityMarketSettings, DemandMultiplier, MarketSettings, MarketView, ProductDemand,
    RemoteMarketView, SocietyScale,
};

use chemifacta_challenge::{ChallengeSession, InspectionReport, InspectionValue};
use chemifacta_lab::{ChemicalAmount, Phase, Vessel, VesselSpec};
use chemifacta_process::{Dimensions, ProcessModel};
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use std::collections::BTreeMap;
use thiserror::Error;

// Also bounds lifetime gross credits/debits so every public signed total fits.
pub const MAX_MONEY: u64 = i64::MAX as u64;

/// ECON2c: the bundled price of elemental sulfur at the deposit, silver/kg
/// (`costs.toml`, which a save does not hold).
pub fn bundled_deposit_sulfur_price_per_kg() -> Result<f64, EconomyError> {
    Ok(chemifacta_industry::Costs::bundled()
        .map_err(|e| EconomyError::Invalid(e.to_string()))?
        .sulfur_per_kg)
}

/// ECON2c: the bundled remote (imported) soda nitre price, silver/kg
/// (`costs.toml`).
pub fn bundled_remote_nitre_price_per_kg() -> Result<f64, EconomyError> {
    Ok(chemifacta_industry::Costs::bundled()
        .map_err(|e| EconomyError::Invalid(e.to_string()))?
        .nitre_remote_per_kg)
}

/// Whole silver for public messages. Keep separators at the presentation edge.
pub fn format_silver(value: u64) -> String {
    let digits = value.to_string();
    let mut result = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(digit);
    }
    result
}

#[derive(Debug, Error)]
pub enum EconomyError {
    #[error("invalid economy data: {0}")]
    Invalid(String),
    #[error("insufficient funds: required {required}, available {available}")]
    InsufficientFunds { required: u64, available: u64 },
    #[error("unknown order: {0}")]
    UnknownOrder(String),
    #[error("order {id} cannot perform this action from {state:?}")]
    InvalidOrderState { id: String, state: OrderState },
    #[error("unknown market item or reagent: {0}")]
    UnknownPrice(String),
    #[error(
        "export capacity for {component}: {remaining_kg} kg left of {monthly_cap_kg} kg this month"
    )]
    ExportCapacity {
        component: String,
        monthly_cap_kg: f64,
        remaining_kg: f64,
    },
    /// BAL6 P9: the freight from the city to the remote market (by the
    /// planet's roads to the nearest port and the sea beyond) is at least the
    /// remote price less the merchant's margin; the merchant does not buy.
    #[error("the merchant does not buy {component}: export price {export_price_per_kg} silver/kg")]
    ExportNotBought {
        component: String,
        export_price_per_kg: f64,
    },
    /// ECON2c: a merchant chemical's outside supply reached its annual limit.
    #[error(
        "outside {chemical} reached this year's limit: {remaining_kg} kg left of {annual_cap_kg} kg"
    )]
    MerchantOutsideCap {
        chemical: String,
        annual_cap_kg: f64,
        remaining_kg: f64,
    },
    /// W3: an order is delivered in its city's region only.
    #[error("order {id} is delivered in region {order_region}, not {region}")]
    OrderRegion {
        id: String,
        order_region: u32,
        region: u32,
    },
    #[error("monetary or date overflow")]
    Overflow,
    #[error("invalid economy TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("client inspection: {0}")]
    Inspection(#[from] chemifacta_challenge::ChallengeError),
    #[error("equipment cost: {0}")]
    Process(#[from] chemifacta_process::ProcessError),
}

fn require(ok: bool, message: &str) -> Result<(), EconomyError> {
    if ok {
        Ok(())
    } else {
        Err(EconomyError::Invalid(message.into()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerCategory {
    Sale,
    Export,
    OrderReward,
    Construction,
    FuelAndRawMaterial,
    Labor,
    Reagent,
    Survey,
    Transport,
    Disposal,
    Loan,
    Repayment,
    Interest,
    /// OPS1: daily upkeep of a region's factories.
    Upkeep,
}

impl LedgerCategory {
    fn income(self) -> bool {
        matches!(
            self,
            Self::Sale | Self::Export | Self::OrderReward | Self::Loan
        )
    }
    fn loan_only(self) -> bool {
        matches!(self, Self::Loan | Self::Repayment | Self::Interest)
    }
}

/// Planet region of a ledger item (W1). Numbers are planet region slots;
/// slot 1 is the founding region with the central laboratory. The default
/// (region 1, no destination) is omitted from saves, so every pre-W1 economy
/// archive and every single-region game keeps its exact bytes. Display names
/// belong to the screen layer; this holds numbers only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerRegion {
    pub region: u32,
    /// Inter-region freight: the receiving region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<u32>,
}

impl Default for LedgerRegion {
    fn default() -> Self {
        Self::HOME
    }
}

impl LedgerRegion {
    /// Founding region (also institution-wide items: loans, labor, orders).
    pub const HOME: Self = Self {
        region: 1,
        destination: None,
    };
    pub fn region(region: u32) -> Self {
        Self {
            region,
            destination: None,
        }
    }
    pub fn route(from: u32, to: u32) -> Self {
        Self {
            region: from,
            destination: Some(to),
        }
    }
    pub fn is_home(&self) -> bool {
        *self == Self::HOME
    }
    fn validate(&self) -> Result<(), EconomyError> {
        require(
            self.region > 0 && self.destination.is_none_or(|d| d > 0 && d != self.region),
            "invalid ledger region",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerEntry {
    pub day: u64,
    pub category: LedgerCategory,
    pub description: String,
    /// Signed whole silver, positive for receipts and negative for payments.
    pub amount: i64,
    pub balance: u64,
    #[serde(default, skip_serializing_if = "LedgerRegion::is_home")]
    pub region: LedgerRegion,
    /// W4 summary row: the merged entries of one 30-day month (older than
    /// [`DETAIL_DAYS`] days). `day` is `last_day`, `amount` the exact sum and
    /// `balance` the balance after the last merged entry. Absent on entries
    /// as booked, which keep their pre-W4 bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<LedgerSummary>,
}

/// Period of a W4 summary row (see [`LedgerEntry::summary`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerSummary {
    pub first_day: u64,
    pub last_day: u64,
    /// Number of merged entries (at least 1).
    pub count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerTotals {
    pub income: u64,
    pub expenses: u64,
    pub net: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderState {
    Offered,
    Accepted,
    Delivered,
    Expired,
    Declined,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderView {
    pub id: String,
    pub title: String,
    pub client: String,
    pub request: String,
    pub component: String,
    pub quality_condition: String,
    pub quantity_condition: String,
    pub minimum_mass_fraction: f64,
    pub minimum_mass_kg: f64,
    pub deadline_days: u64,
    pub reward: u64,
    pub state: OrderState,
    pub accepted_day: Option<u64>,
    pub deadline_day: Option<u64>,
    pub remaining_days: Option<u64>,
    pub inspections: Vec<InspectionReport>,
    /// W3: the planet region of the client's city (where it is delivered).
    pub region: u32,
}

/// PERF4: what the top bar shows (the day, the funds, today's balance and what
/// is owed past due): the same values as in `EconomyView`, without the ledger,
/// orders and loans the bar does not use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarView {
    pub day: u64,
    pub funds: u64,
    pub today_net: i64,
    pub arrears_total: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EconomyView {
    pub day: u64,
    pub funds: u64,
    pub today_net: i64,
    pub month: LedgerTotals,
    pub ledger: Vec<LedgerEntry>,
    pub orders: Vec<OrderView>,
    #[serde(default)]
    pub loans: Vec<LoanView>,
    #[serde(default)]
    pub arrears_total: u64,
    pub provisional_note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderSubmissionReport {
    pub order_id: String,
    pub inspection: InspectionReport,
    /// On success the caller must consume the entire submitted lot atomically
    /// with this economy state, including storage persistence. False on failure.
    pub consume_submission: bool,
    pub credited_funds: u64,
    pub total_funds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketQuote {
    pub component: String,
    pub mass_kg: InspectionValue,
    pub purity: InspectionValue,
    pub quality_coefficient: f64,
    pub base_price_per_kg: f64,
    pub demand_price_coefficient: f64,
    pub amount: u64,
    pub transport_days: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketSaleReport {
    pub quote: MarketQuote,
    pub consume_submission: bool,
    pub credited_funds: u64,
    pub total_funds: u64,
    pub settlement_day: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayReport {
    pub day: u64,
    pub labor_cost: u64,
    pub labor_paid: bool,
    pub total_funds: u64,
    pub expired_orders: Vec<String>,
    #[serde(default)]
    pub loan_payments: Vec<LoanRepaymentReport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fertilizer_deliveries: Vec<FertilizerFeedDelivery>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feedstock_deliveries: Vec<FeedstockDelivery>,
    /// POLY1e: the day's crude rubber at the port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rubber_delivery: Option<RubberDelivery>,
    /// POLY1c-2: the day's dairy skim-milk purchases per region.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub milk_deliveries: Vec<MilkDelivery>,
    /// FERM1-2: the day's crop purchases per region and crop.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crop_deliveries: Vec<CropDelivery>,
    /// FERM3: the day's purchases of hide pieces, bones and meat.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animal_deliveries: Vec<AnimalDelivery>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Order {
    definition: OrderDefinition,
    state: OrderState,
    accepted_day: Option<u64>,
    deadline_day: Option<u64>,
    session: ChallengeSession,
}

impl Order {
    fn view(&self, day: u64) -> OrderView {
        let d = &self.definition;
        OrderView {
            id: d.id.clone(),
            title: d.title.clone(),
            client: d.client.clone(),
            request: d.request.clone(),
            component: d.component.clone(),
            quality_condition: d.quality_condition.clone(),
            quantity_condition: d.quantity_condition.clone(),
            minimum_mass_fraction: d.minimum_mass_fraction,
            minimum_mass_kg: d.minimum_mass_kg,
            deadline_days: d.deadline_days,
            reward: d.reward,
            state: self.state,
            accepted_day: self.accepted_day,
            deadline_day: self.deadline_day,
            remaining_days: if self.state == OrderState::Accepted {
                self.deadline_day
                    .map(|deadline| deadline.saturating_sub(day))
            } else {
                None
            },
            inspections: self.session.player_view().inspections,
            region: market::order_region(self),
        }
    }
}

/// Seed and day checkpoint for deterministic demand-driven requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OrderGenerator {
    seed: u64,
    last_processed_day: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PendingSale {
    arrival_day: u64,
    amount: u64,
    component: String,
    #[serde(default = "sale_category", skip_serializing_if = "is_sale_category")]
    category: LedgerCategory,
}

fn sale_category() -> LedgerCategory {
    LedgerCategory::Sale
}
fn is_sale_category(category: &LedgerCategory) -> bool {
    *category == LedgerCategory::Sale
}

/// Saved and replayed economy state (`archive` writes its JSON forms).
#[derive(Debug, Clone, PartialEq)]
struct State {
    day: u64,
    funds: u64,
    gross_income: u64,
    gross_expenses: u64,
    ledger: ledger::Ledger,
    orders: Vec<Order>,
    generator: OrderGenerator,
    pending_sales: Vec<PendingSale>,
    market: Option<MarketState>,
    exports: Option<export::ExportState>,
    // Missing on pre-loan archives; never infer debt from old ledger balances.
    loans: Vec<loan::Loan>,
    /// W3 city markets of planet regions 2.. (absent before any is opened).
    cities: std::collections::BTreeMap<u32, market::CityMarket>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    ConfigureExports {
        settings: ExportSettings,
    },
    Export {
        component: String,
        inventory: Vec<ChemicalAmount>,
        transport_days: u64,
        /// Capture the assumptions on first use; replay never reads new defaults.
        settings: Option<ExportSettings>,
        /// W3: a city merchant of another region, whose settings were captured
        /// when its market opened (absent: the founding region).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<u32>,
    },
    Borrow {
        kind: String,
    },
    RepayLoan {
        kind: String,
    },
    MarketPopulation {
        population: u64,
    },
    /// W3: open the market and merchant of a planet region's city.
    OpenCityMarket {
        region: u32,
        settings: CityMarketSettings,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fertilizer_soil: Option<RegionSoilProfile>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        soap_hardness_mg_l: Option<f64>,
        /// ECON2b-1: the city's acid freight when the merchant chemical
        /// markets have started.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        acid_freight_per_kg: Option<f64>,
        /// POLY1c-2: climate profile for the regional milk supply pool.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        milk_profile: Option<MilkRegionProfile>,
    },
    /// ECON2b-1: the merchant's sulfuric acid and ammonia become two-sided
    /// model A markets (a new game at its start, an older save on its next
    /// day).
    AdoptChemicalMarkets {
        settings: Box<ChemicalMarketSettings>,
        /// Each open city's acid freight (BAL7b F2), silver per kg.
        acid_freight: Vec<(u32, f64)>,
        /// ECON2c: the reviewed P2O5 reference price of an older save's
        /// fertilizer market (absent: ECON2b-1 form, no change).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fertilizer_p2o5_reference_price_per_kg: Option<f64>,
    },
    /// ECON2c: adopt revised merchant/reagent/operating/fertilizer prices and
    /// annual outside supply caps on an older save (once, on its next day).
    AdoptMerchantPriceReview {
        chemical_settings: Box<ChemicalMarketSettings>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nitric_outside_annual_cap_kg: Option<f64>,
        fertilizer_p2o5_reference_price_per_kg: f64,
    },
    /// ECON2b-1: what a region's works bought from their merchant today.
    MerchantPurchase {
        region: u32,
        chemical: MerchantChemical,
        micrograms: u64,
    },
    /// ECON1b: a save that began with P7 starts model A (soda ash) today.
    AdoptResidualMarket {
        settings: ResidualSettings,
    },
    /// MET1d-2: pig iron joins model A (at a save's first blast furnace).
    AdoptPigIronMarket {
        settings: PigIronSettings,
    },
    /// MET2a-2: sell cement copper to the outside refiner (`copper_fraction`
    /// is the copper share of the lot sold; a command recorded before it
    /// existed replays with the share its price was for).
    SellCementCopper {
        kg: f64,
        #[serde(default = "default_cement_copper_fraction")]
        copper_fraction: f64,
        transport_days: u64,
        settings: copper_market::CopperSaleSettings,
    },
    /// ELEC3d: sell anode slime to the merchant, who pays for the silver and the gold in it
    /// (`silver_kg` and `gold_kg` are the metals the lot holds).
    SellAnodeSlime {
        kg: f64,
        silver_kg: f64,
        gold_kg: f64,
        transport_days: u64,
        settings: copper_trade::SlimeSaleSettings,
    },
    /// MET2b-3: sell blister copper to the merchant, who pays for the copper, the silver
    /// and the gold in it at the blister buying terms (`copper_kg`, `silver_kg` and
    /// `gold_kg` are the metals the lot holds). Appended after the older variants.
    SellBlisterCopper {
        kg: f64,
        copper_kg: f64,
        silver_kg: f64,
        gold_kg: f64,
        transport_days: u64,
        settings: copper_trade::BlisterSaleSettings,
    },
    /// MET3b-2: sell silver bullion (and the gold of a doré) to a region's mint at the parity
    /// (`silver_kg` and `gold_kg` are the metals the lot holds; `kg` is the whole lot).
    /// Appended after the older variants.
    SellSilverBullion {
        region: u32,
        kg: f64,
        silver_kg: f64,
        gold_kg: f64,
        transport_days: u64,
        settings: silver_trade::MintSettings,
    },
    /// MET1d-2: sell pig iron by weight at a region's city market.
    SellPigIron {
        region: u32,
        kg: f64,
        transport_days: u64,
    },
    /// HP1e-2: start the nitric acid market (at a save's first nitric acid
    /// works).
    AdoptNitricMarket {
        settings: ChemicalSettings,
    },
    /// ECON4d: start the new method of the three basic chemicals (a new
    /// game's; an older save never has it).
    AdoptNewMethods {
        settings: NewMethodSettings,
    },
    /// PH1c: turn on the phase limits of a new game, or follow a new phase or
    /// revised phase data: the size and clients of special orders.
    SetSocietyScale {
        scale: SocietyScale,
    },
    /// HP1e-2: sell nitric acid (by its pure HNO3) into a city's nitric acid
    /// market.
    SellNitricAcid {
        region: u32,
        micrograms: u64,
        transport_days: u64,
    },
    /// HP1d: sell liquid ammonia (by its pure NH3) into a city's merchant
    /// ammonia market (ECON2).
    SellAmmonia {
        region: u32,
        micrograms: u64,
        transport_days: u64,
    },
    /// CER1d: glass or lime joins model A (at a save's first glassworks or
    /// lime kiln).
    AdoptWareMarket {
        ware: Ware,
        settings: Box<WareSettings>,
    },
    /// CER1d: sell glass (by weight, its grades: code → kg) or quicklime (by
    /// weight, no grades) at a region's city market. ELEC2d: bleaching powder
    /// (by weight; grades: its available chlorine fraction) or caustic soda
    /// (by pure NaOH, no grades).
    SellWare {
        ware: Ware,
        region: u32,
        kg: f64,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        grades: BTreeMap<String, f64>,
        transport_days: u64,
    },
    /// ACID2d-1: initialize or update regional fertilizer markets & soil profiles.
    EnsureFertilizerMarkets {
        soil_by_region: Vec<(u32, RegionSoilProfile)>,
    },
    /// ACID2d-1: set standing daily purchase rate (kg/day) of phosphate rock or bone ash.
    SetFertilizerFeedOrder {
        region: u32,
        feedstock: FertilizerFeedstock,
        kg_per_day: f64,
    },
    /// ACID2d-1: sell a fertilizer lot priced by nutrient sub-markets & efficacy.
    SellFertilizer {
        region: u32,
        total_mass_kg: f64,
        effective_n_kg: f64,
        effective_p2o5_kg: f64,
        effective_k2o_kg: f64,
        transport_days: u64,
    },
    /// FAT1d: start the wash-based soap market and feedstock supply pools.
    AdoptSoapMarket {
        settings: SoapMarketSettings,
        region_hardness_mg_l: Vec<(u32, f64)>,
    },
    /// POLY1e: the port's crude rubber, and a standing order for it.
    AdoptRubberImport {
        settings: RubberImportSettings,
    },
    SetRubberOrder {
        kg_per_day: f64,
    },
    /// POLY1c-2: start the regional dairy skim-milk supply pools (at a save's first casein works),
    /// capturing settings and region climate profiles into the replay log.
    AdoptMilkSupply {
        settings: MilkSupplySettings,
        profiles: Vec<(u32, MilkRegionProfile)>,
    },
    /// POLY1c-2: configure daily skim-milk buying rate (kg/day) in a region.
    SetMilkOrder {
        region: u32,
        kg_per_day: f64,
    },
    /// FERM1-2: a region's standing daily order of a crop, kg/day (0 stops);
    /// the first order of a save captures the settings.
    SetCropOrder {
        region: u32,
        crop: String,
        kg_per_day: f64,
        climate_zone: String,
        settings: CropSupplySettings,
    },
    /// FERM3: a region's standing daily order of hide pieces, bones or meat,
    /// kg/day (0 stops); the first order of a save captures the settings.
    SetAnimalOrder {
        region: u32,
        supply: String,
        kg_per_day: f64,
        settings: AnimalSupplySettings,
    },
    /// FAT1d: configure daily buying rate (kg/day) of tallow or coconut oil.
    SetSoapFeedOrder {
        region: u32,
        feedstock: Feedstock,
        kg_per_day: f64,
    },
    /// FAT1d: sync city river water hardness (Ca + Mg as CaCO3 mg/L).
    UpdateSoapHardness {
        hardness_mg_l: Vec<(u32, f64)>,
    },
    /// FAT1d: sell soap (by weight, active fraction and chain molar mass).
    SellSoap {
        region: u32,
        kg: f64,
        active_fraction: f64,
        mean_soap_kg_per_mol: f64,
        free_alkali_oh_mol_per_kg: f64,
        transport_days: u64,
    },
    Accept {
        id: String,
    },
    Decline {
        id: String,
    },
    Submit {
        id: String,
        inventory: Vec<ChemicalAmount>,
        /// W3: the region the lot comes from (absent: the founding region).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<u32>,
    },
    AdvanceDay {
        equipment_count: u64,
    },
    AdvanceDayReserved {
        equipment_count: u64,
        reserved_silver: u64,
    },
    Post {
        category: LedgerCategory,
        amount: u64,
        description: String,
        income: bool,
        #[serde(default, skip_serializing_if = "LedgerRegion::is_home")]
        region: LedgerRegion,
    },
    Sell {
        component: String,
        inventory: Vec<ChemicalAmount>,
        transport_days: Option<u64>,
        /// W3: a city market of another region (absent: the founding region).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<u32>,
    },
    /// ECON5: sell a raw good of the regional warehouse to the city's
    /// merchant: `counted_kg` of what the price counts in a lot of `lot_kg`.
    /// Appended after the older variants.
    SellRaw {
        region: u32,
        code: String,
        lot_kg: f64,
        counted_kg: f64,
        transport_days: u64,
        terms: RawTerms,
    },
}

/// Pre-W4 archives: every entry as booked, the whole replay log.
const LEGACY_SCHEMA: u32 = 2;
/// W4 archives: summary rows, a verified snapshot and the log after it.
const SCHEMA: u32 = 3;
/// Days between verified replay snapshots (taken on days 31, 61, ...).
pub const SNAPSHOT_INTERVAL_DAYS: u64 = 30;

/// Whether the day update reaching `day` takes a replay snapshot.
fn snapshot_day(day: u64) -> bool {
    day > SNAPSHOT_INTERVAL_DAYS && (day - 1).is_multiple_of(SNAPSHOT_INTERVAL_DAYS)
}

#[derive(Debug, Clone, PartialEq)]
struct SaveData {
    /// `LEGACY_SCHEMA` keeps the pre-W4 meaning (no summary rows, no
    /// snapshot) and bytes; only `Economy::new_legacy_archive` creates one.
    schema_version: u32,
    seed: u64,
    config: EconomyConfig,
    definitions: Vec<OrderDefinition>,
    /// Verified snapshot the replay log starts from (none: `with_config`).
    base: Option<std::sync::Arc<State>>,
    state: State,
    /// Successful commands after `base`.
    commands: chunked::Chunked<Command>,
}

/// Backend archive with validated deterministic replay, never a public DTO.
#[derive(Debug, Clone, PartialEq)]
pub struct Economy {
    data: SaveData,
}

impl Serialize for Economy {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        archive::serialize(&self.data, serializer)
    }
}

impl<'de> Deserialize<'de> for Economy {
    /// Validates by replay. A pre-W4 (schema 2) archive is validated with its
    /// own meaning, then replayed from the start with summary rows and
    /// snapshots: it loads as the economy that history gives today.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let economy = Self {
            data: archive::deserialize(deserializer)?,
        };
        economy.validate().map_err(D::Error::custom)?;
        if economy.data.schema_version == LEGACY_SCHEMA {
            return economy.migrate().map_err(D::Error::custom);
        }
        Ok(economy)
    }
}

enum ResultData {
    Updated,
    Order(OrderView),
    Submission(OrderSubmissionReport),
    Day(DayReport),
    Entry(LedgerEntry),
    Sale(MarketSaleReport),
    Loan(LoanView),
    LoanRepayment(LoanRepaymentReport),
}

impl Economy {
    pub fn new(seed: u64) -> Result<Self, EconomyError> {
        Self::with_config(seed, EconomyConfig::bundled()?, OrderDefinition::bundled()?)
    }

    pub fn with_config(
        seed: u64,
        config: EconomyConfig,
        definitions: Vec<OrderDefinition>,
    ) -> Result<Self, EconomyError> {
        config.validate()?;
        // Today's and this month's totals read detail rows only (W4).
        require(
            config.days_per_month <= DETAIL_DAYS,
            "a month must not exceed the ledger's detail days",
        )?;
        config::validate_orders(&definitions)?;
        let orders = definitions
            .iter()
            .enumerate()
            .map(|(index, d)| {
                Ok(Order {
                    definition: d.clone(),
                    state: OrderState::Offered,
                    accepted_day: None,
                    deadline_day: None,
                    session: ChallengeSession::new(
                        d.inspection_definition()?,
                        seed.wrapping_add(index as u64),
                    )?,
                })
            })
            .collect::<Result<Vec<_>, EconomyError>>()?;
        let state = State {
            day: 1,
            funds: config.starting_funds,
            gross_income: 0,
            gross_expenses: 0,
            ledger: Default::default(),
            orders,
            generator: OrderGenerator {
                seed,
                last_processed_day: 1,
            },
            pending_sales: vec![],
            market: config.market.as_ref().map(MarketState::new),
            exports: None,
            loans: vec![],
            cities: Default::default(),
        };
        Ok(Self {
            data: SaveData {
                schema_version: SCHEMA,
                seed,
                config,
                definitions,
                base: None,
                state,
                commands: Default::default(),
            },
        })
    }

    /// Test fixtures only: `Economy::new` with the pre-W4 meaning (every
    /// entry kept, no snapshot) that writes the schema 2 archive, byte for
    /// byte as revision 7d2e1dc. Loading that archive gives a current one.
    #[doc(hidden)]
    pub fn new_legacy_archive(seed: u64) -> Result<Self, EconomyError> {
        let mut config = EconomyConfig::bundled()?;
        if let Some(m) = &mut config.market {
            m.fertilizer = None;
        }
        let mut economy = Self::with_config(seed, config, OrderDefinition::bundled()?)?;
        economy.data.schema_version = LEGACY_SCHEMA;
        Ok(economy)
    }

    #[doc(hidden)]
    pub fn is_legacy_archive(&self) -> bool {
        self.data.schema_version == LEGACY_SCHEMA
    }

    pub fn bar_view(&self) -> BarView {
        let s = &self.data.state;
        BarView {
            day: s.day,
            funds: s.funds,
            today_net: s.ledger.totals_since(s.day).net,
            arrears_total: self.arrears_total(),
        }
    }

    pub fn player_view(&self) -> EconomyView {
        let s = &self.data.state;
        let month_start =
            (s.day - 1) / self.data.config.days_per_month * self.data.config.days_per_month + 1;
        EconomyView {
            day: s.day,
            funds: s.funds,
            today_net: s.ledger.totals_since(s.day).net,
            month: s.ledger.totals_since(month_start),
            ledger: s.ledger.to_vec(),
            orders: s.orders.iter().map(|order| order.view(s.day)).collect(),
            loans: self.loan_views(),
            arrears_total: self.arrears_total(),
            provisional_note: self.data.config.provisional_note.clone(),
        }
    }

    /// Cheap internal integration reads; avoid cloning the complete public
    /// ledger and order board at every regional bookkeeping boundary.
    pub fn day(&self) -> u64 {
        self.data.state.day
    }

    pub fn funds(&self) -> u64 {
        self.data.state.funds
    }

    /// Bind the trading city's actual population; persisted as a replay input.
    pub fn set_market_population(&mut self, population: u64) -> Result<(), EconomyError> {
        self.commit(Command::MarketPopulation { population })?;
        Ok(())
    }

    pub fn market_view(&self) -> Vec<MarketView> {
        market::views(&self.data)
    }

    pub fn export_view(&self) -> Vec<ExportView> {
        export::views(&self.data)
    }

    /// Persist new merchant assumptions without resetting this month's usage.
    pub fn set_export_settings(&mut self, settings: ExportSettings) -> Result<(), EconomyError> {
        self.commit(Command::ConfigureExports { settings })?;
        Ok(())
    }

    /// Same reproducible buyer assay as the market. The whole offered lot must
    /// fit the remaining cap; callers can retain and re-quote a partial lot.
    pub fn export_quote(
        &self,
        component: &str,
        material: &Vessel,
    ) -> Result<MarketQuote, EconomyError> {
        export_quote(&self.data, component, &material.inventory)
    }

    /// Reserves merchant capacity at dispatch; pays once at regional city
    /// arrival. The host owns the matching M11 cargo and transport expenditure.
    pub fn sell_to_export_with_transport_days(
        &mut self,
        component: &str,
        material: &Vessel,
        days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        match self.commit(Command::Export {
            component: component.into(),
            inventory: material.inventory.clone(),
            transport_days: days,
            settings: self
                .data
                .state
                .exports
                .is_none()
                .then(|| export::settings(&self.data)),
            region: None,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// Open the market and merchant of a planet region's city (W3, slot ≥ 2,
    /// once). The settings are captured in the replay command.
    pub fn open_city_market(
        &mut self,
        region: u32,
        settings: CityMarketSettings,
    ) -> Result<(), EconomyError> {
        self.open_city_market_with_region_data(region, settings, None, None)
    }

    /// ACID2d-1: open a region's city market with its derived regional soil profile.
    pub fn open_city_market_with_soil(
        &mut self,
        region: u32,
        settings: CityMarketSettings,
        fertilizer_soil: Option<RegionSoilProfile>,
    ) -> Result<(), EconomyError> {
        self.open_city_market_with_region_data(region, settings, fertilizer_soil, None)
    }

    /// FAT1d: open a region's city market with its city intake water hardness.
    pub fn open_city_market_with_hardness(
        &mut self,
        region: u32,
        settings: CityMarketSettings,
        soap_hardness_mg_l: Option<f64>,
    ) -> Result<(), EconomyError> {
        self.open_city_market_with_region_data(region, settings, None, soap_hardness_mg_l)
    }

    /// Open a region's city market with both its derived soil profile and water hardness.
    pub fn open_city_market_with_region_data(
        &mut self,
        region: u32,
        settings: CityMarketSettings,
        fertilizer_soil: Option<RegionSoilProfile>,
        soap_hardness_mg_l: Option<f64>,
    ) -> Result<(), EconomyError> {
        self.open_city_market_with_freight(
            region,
            settings,
            fertilizer_soil,
            soap_hardness_mg_l,
            0.0,
        )
    }

    /// `open_city_market_with_region_data` with the city's acid freight
    /// (ECON2b-1; recorded only once the merchant chemical markets have
    /// started).
    pub fn open_city_market_with_freight(
        &mut self,
        region: u32,
        settings: CityMarketSettings,
        fertilizer_soil: Option<RegionSoilProfile>,
        soap_hardness_mg_l: Option<f64>,
        acid_freight_per_kg: f64,
    ) -> Result<(), EconomyError> {
        self.open_city_market_with_region_markets(
            region,
            settings,
            fertilizer_soil,
            soap_hardness_mg_l,
            acid_freight_per_kg,
            None,
        )
    }

    /// `open_city_market_with_freight` with the city's milk climate profile
    /// (POLY1c-2; recorded only once `milk_supply` has started).
    pub fn open_city_market_with_region_markets(
        &mut self,
        region: u32,
        settings: CityMarketSettings,
        fertilizer_soil: Option<RegionSoilProfile>,
        soap_hardness_mg_l: Option<f64>,
        acid_freight_per_kg: f64,
        milk_profile: Option<MilkRegionProfile>,
    ) -> Result<(), EconomyError> {
        let soap_hardness_mg_l = if self.soap_market_started() {
            soap_hardness_mg_l
        } else {
            None
        };
        let acid_freight_per_kg = self
            .chemical_markets_started()
            .then_some(acid_freight_per_kg);
        let milk_profile = if self.milk_supply_started() {
            milk_profile
        } else {
            None
        };
        self.commit(Command::OpenCityMarket {
            region,
            settings,
            fertilizer_soil,
            soap_hardness_mg_l,
            acid_freight_per_kg,
            milk_profile,
        })?;
        Ok(())
    }

    /// ECON2b-1: whether `adopt_chemical_markets` would start the merchant
    /// chemical markets (a game with the demand model that has not).
    pub fn chemical_markets_pending(&self) -> bool {
        self.data
            .state
            .market
            .as_ref()
            .is_some_and(|m| m.chemicals.is_none())
    }

    pub fn chemical_markets_started(&self) -> bool {
        chemical_market::markets(&self.data).is_some()
    }

    /// ECON2c: whether `adopt_merchant_price_review` would update an older
    /// save (it has merchant chemical markets from ECON2b without ECON2c).
    pub fn merchant_price_review_pending(&self) -> bool {
        self.chemical_markets_started() && !self.merchant_price_review_adopted()
    }

    pub fn merchant_price_review_adopted(&self) -> bool {
        chemical_market::price_review_adopted(&self.data)
    }

    /// ECON2c: adopt the revised chemical market caps, reagent/operating
    /// prices and fertilizer P2O5 price in one replayed command.
    pub fn adopt_merchant_price_review(&mut self) -> Result<bool, EconomyError> {
        if !self.merchant_price_review_pending() {
            return Ok(false);
        }
        self.commit(Command::AdoptMerchantPriceReview {
            chemical_settings: Box::new(ChemicalMarketSettings::bundled()?),
            nitric_outside_annual_cap_kg: bundled_nitric_settings()?.outside_annual_cap_kg,
            fertilizer_p2o5_reference_price_per_kg:
                crate::fertilizer_market::FertilizerMarketSettings::bundled()?
                    .p2o5
                    .reference_price_per_kg,
        })?;
        Ok(true)
    }

    /// ECON2b-1: start the merchant's sulfuric acid and ammonia markets in
    /// every open city, with the bundled settings captured in one replayed
    /// command; `acid_freight` gives each open city's acid freight (absent:
    /// none). Returns whether they started.
    pub fn adopt_chemical_markets(
        &mut self,
        acid_freight: &std::collections::BTreeMap<u32, f64>,
    ) -> Result<bool, EconomyError> {
        // ECON2c: an older save's fertilizer market takes the reviewed P2O5
        // price with the reviewed settings.
        let p2o5 = crate::fertilizer_market::FertilizerMarketSettings::bundled()?
            .p2o5
            .reference_price_per_kg;
        self.adopt_chemical_markets_with(
            ChemicalMarketSettings::bundled()?,
            Some(p2o5),
            acid_freight,
        )
    }

    /// `adopt_chemical_markets` with the settings (and the fertilizer P2O5
    /// price, None: unchanged) the caller gives: tests build the ECON2b-1
    /// form of an older save with it; the game uses the bundled ones.
    #[doc(hidden)]
    pub fn adopt_chemical_markets_with(
        &mut self,
        settings: ChemicalMarketSettings,
        fertilizer_p2o5_reference_price_per_kg: Option<f64>,
        acid_freight: &std::collections::BTreeMap<u32, f64>,
    ) -> Result<bool, EconomyError> {
        if !self.chemical_markets_pending() {
            return Ok(false);
        }
        self.commit(Command::AdoptChemicalMarkets {
            settings: Box::new(settings),
            fertilizer_p2o5_reference_price_per_kg,
            acid_freight: acid_freight
                .iter()
                .filter(|(region, _)| self.has_city_market(**region))
                .map(|(&region, &value)| (region, value))
                .collect(),
        })?;
        Ok(true)
    }

    /// ECON2b-1: the region's merchant market as its works meet it today
    /// (None: before the markets, or without a city market).
    pub fn merchant_day_book(&self, region: u32) -> Option<MerchantBook> {
        chemical_market::book(&self.data, region, chemical_market::BookBasis::Day)
    }

    /// ECON2b-1: the region's merchant market for the quote of a new works:
    /// today's sales, after the works already there have bought as they did
    /// on the previous day.
    pub fn merchant_quote_book(&self, region: u32) -> Option<MerchantBook> {
        chemical_market::book(&self.data, region, chemical_market::BookBasis::Quote)
    }

    /// ECON2b-1: record what the region's works bought today (booked
    /// silver is posted apart, as every works' purchase).
    pub fn record_merchant_purchase(
        &mut self,
        region: u32,
        chemical: MerchantChemical,
        micrograms: u64,
    ) -> Result<(), EconomyError> {
        self.commit(Command::MerchantPurchase {
            region,
            chemical,
            micrograms,
        })?;
        Ok(())
    }

    /// ECON2b-1: the city's merchant chemical markets (for the screens).
    pub fn chemical_market_view(&self, region: u32) -> Option<ChemicalMarketView> {
        chemical_market::view(&self.data, region)
    }

    /// ECON1b: start model A (soda ash in every city market and the shared
    /// remote market) in a save that began with P7, with the bundled
    /// settings, from its state today (one replayed command). Returns whether
    /// it started; a new game, a save that already has it, or one without the
    /// demand model is unchanged.
    pub fn ensure_residual_market(&mut self) -> Result<bool, EconomyError> {
        if !self.residual_market_pending() {
            return Ok(false);
        }
        self.commit(Command::AdoptResidualMarket {
            settings: ResidualSettings::bundled()?,
        })?;
        Ok(true)
    }

    /// MET1d-2: start the pig iron market (model A in every city market open
    /// today; later cities join when they open), with the bundled settings
    /// captured in the replayed command. Returns whether it started.
    pub fn ensure_pig_iron_market(&mut self) -> Result<bool, EconomyError> {
        if self.data.state.market.is_none() || iron_market::adopted(&self.data) {
            return Ok(false);
        }
        self.commit(Command::AdoptPigIronMarket {
            settings: PigIronSettings::bundled()?,
        })?;
        Ok(true)
    }

    /// CER1d: start the glass or lime market (model A in every city market
    /// open today; later cities join when they open), with the bundled
    /// settings captured in the replayed command. Returns whether it
    /// started.
    pub fn ensure_ware_market(&mut self, ware: Ware) -> Result<bool, EconomyError> {
        if self.data.state.market.is_none() || ceramics_market::adopted(&self.data, ware) {
            return Ok(false);
        }
        self.commit(Command::AdoptWareMarket {
            ware,
            settings: Box::new(WareSettings::bundled(ware)?),
        })?;
        Ok(true)
    }

    /// CER1d: whether the glass or lime market has started.
    pub fn ware_market_started(&self, ware: Ware) -> bool {
        ceramics_market::adopted(&self.data, ware)
    }

    /// CER1d: the glass or lime market of a region's city (None before the
    /// market started or without a city).
    pub fn ware_view(&self, ware: Ware, region: u32) -> Result<Option<WareView>, EconomyError> {
        ceramics_market::view(&self.data, ware, region)
    }

    /// CER1d: the quote for selling `kg` of glass (with its grades, code →
    /// kg) or quicklime at a region's city (by weight; read only).
    pub fn ware_quote_in(
        &self,
        ware: Ware,
        region: u32,
        kg: f64,
        grades: &BTreeMap<String, f64>,
    ) -> Result<MarketQuote, EconomyError> {
        ware_quote(&self.data, ware, region, kg, grades)
    }

    /// CER1d: sell glass or quicklime at a region's city; paid on arrival.
    pub fn sell_ware_in(
        &mut self,
        ware: Ware,
        region: u32,
        kg: f64,
        grades: &BTreeMap<String, f64>,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        match self.commit(Command::SellWare {
            ware,
            region,
            kg,
            grades: grades.clone(),
            transport_days,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// FAT1d: start the soap market and feedstock supply pools across open cities.
    pub fn ensure_soap_market(
        &mut self,
        region_hardness_mg_l: BTreeMap<u32, f64>,
    ) -> Result<bool, EconomyError> {
        if self.data.state.market.is_none() || soap_market::adopted(&self.data) {
            return Ok(false);
        }
        self.commit(Command::AdoptSoapMarket {
            settings: SoapMarketSettings::bundled()?,
            region_hardness_mg_l: region_hardness_mg_l.into_iter().collect(),
        })?;
        Ok(true)
    }

    /// FAT1d: whether the soap market has started.
    pub fn soap_market_started(&self) -> bool {
        soap_market::adopted(&self.data)
    }

    /// FAT1d: read-only soap & feedstock view of a region's city.
    pub fn soap_market_view(
        &self,
        region: u32,
        current_hardness_mg_l: f64,
    ) -> Result<Option<SoapMarketView>, EconomyError> {
        soap_market::view(&self.data, region, current_hardness_mg_l)
    }

    /// PH1g: the river hardness that leaves region `region`'s tallow to the
    /// city's soap makers (None: the water is not the cause).
    pub fn soap_hard_water_mg_l(&self, region: u32) -> Option<f64> {
        soap_market::hard_water_takes_tallow(&self.data, region)
    }

    /// FAT1d: configure daily purchase target (kg/day, 0 stops) of tallow or coconut oil.
    pub fn set_soap_feed_order(
        &mut self,
        region: u32,
        feedstock: Feedstock,
        kg_per_day: f64,
    ) -> Result<(), EconomyError> {
        self.commit(Command::SetSoapFeedOrder {
            region,
            feedstock,
            kg_per_day,
        })?;
        Ok(())
    }

    /// POLY1e: start the port's crude rubber (at the first rubber works),
    /// its settings captured in the replayed command.
    pub fn ensure_rubber_import(&mut self) -> Result<bool, EconomyError> {
        if self.data.state.market.is_none() || rubber_import::adopted(&self.data) {
            return Ok(false);
        }
        self.commit(Command::AdoptRubberImport {
            settings: RubberImportSettings::bundled()?,
        })?;
        Ok(true)
    }

    /// POLY1e: the port's crude rubber, once started.
    pub fn rubber_import(&self) -> Option<RubberImport> {
        rubber_import::view(&self.data)
    }

    /// POLY1e: the daily order of crude rubber at the port, kg (0 stops).
    pub fn set_rubber_order(&mut self, kg_per_day: f64) -> Result<(), EconomyError> {
        self.commit(Command::SetRubberOrder { kg_per_day })?;
        Ok(())
    }

    /// POLY1c-2: whether the regional milk supply pools have started.
    pub fn milk_supply_started(&self) -> bool {
        milk_supply::adopted(&self.data)
    }

    /// POLY1c-2: start the regional milk supply pools (at a save's first casein works),
    /// capturing bundled settings and each open region's climate profile.
    pub fn ensure_milk_supply(
        &mut self,
        profiles: Vec<(u32, MilkRegionProfile)>,
    ) -> Result<bool, EconomyError> {
        if self.data.state.market.is_none() || milk_supply::adopted(&self.data) {
            return Ok(false);
        }
        self.commit(Command::AdoptMilkSupply {
            settings: MilkSupplySettings::bundled()?,
            profiles,
        })?;
        Ok(true)
    }

    /// POLY1c-2: view of a region's daily dairy skim-milk supply pool.
    pub fn milk_supply_view(
        &self,
        region: u32,
        climate_hint: Option<&str>,
    ) -> Result<Option<MilkRegionView>, EconomyError> {
        milk_supply::view(&self.data, region, climate_hint)
    }

    /// POLY1c-2: configure a region's standing daily skim-milk order, kg/day (0 stops).
    pub fn set_milk_order(&mut self, region: u32, kg_per_day: f64) -> Result<(), EconomyError> {
        self.commit(Command::SetMilkOrder { region, kg_per_day })?;
        Ok(())
    }

    /// FERM1-2: view of a region's crop supply (grain, sugar root, tuber).
    pub fn crop_supply_view(
        &self,
        region: u32,
        climate_hint: Option<&str>,
    ) -> Result<Option<CropRegionView>, EconomyError> {
        crop_supply::view(&self.data, region, climate_hint)
    }

    /// FERM1-2: a region's standing daily order of a crop, kg/day (0 stops).
    /// `climate_zone` is the region's climate class (the supply's tier).
    pub fn set_crop_order(
        &mut self,
        region: u32,
        crop: &str,
        kg_per_day: f64,
        climate_zone: &str,
    ) -> Result<(), EconomyError> {
        self.commit(Command::SetCropOrder {
            region,
            crop: crop.to_owned(),
            kg_per_day,
            climate_zone: climate_zone.to_owned(),
            settings: CropSupplySettings::bundled()?,
        })?;
        Ok(())
    }

    /// FERM3: hide pieces, bones and meat of a region as the order panel reads
    /// them.
    pub fn animal_supply_view(
        &self,
        region: u32,
    ) -> Result<Option<AnimalRegionView>, EconomyError> {
        animal_supply::view(&self.data, region)
    }

    /// FERM3: a standing daily order, kg/day (0 stops).
    pub fn set_animal_order(
        &mut self,
        region: u32,
        supply: &str,
        kg_per_day: f64,
    ) -> Result<(), EconomyError> {
        self.commit(Command::SetAnimalOrder {
            region,
            supply: supply.to_owned(),
            kg_per_day,
            settings: AnimalSupplySettings::bundled()?,
        })?;
        Ok(())
    }

    /// FAT1d: sync city river water hardness (mg/L as CaCO3).
    pub fn update_soap_hardness(
        &mut self,
        hardness_mg_l: BTreeMap<u32, f64>,
    ) -> Result<(), EconomyError> {
        if self.soap_market_started() {
            self.commit(Command::UpdateSoapHardness {
                hardness_mg_l: hardness_mg_l.into_iter().collect(),
            })?;
        }
        Ok(())
    }

    /// FAT1d: quote selling `kg` of soap at a region's city.
    pub fn soap_quote_in(
        &self,
        region: u32,
        kg: f64,
        active_fraction: f64,
        mean_soap_kg_per_mol: f64,
        free_alkali_oh_mol_per_kg: f64,
    ) -> Result<SoapQuote, EconomyError> {
        soap_market::quote(
            &self.data,
            region,
            kg,
            active_fraction,
            mean_soap_kg_per_mol,
            free_alkali_oh_mol_per_kg,
        )
    }

    /// FAT1d: sell soap at a region's city; paid upon transport arrival.
    pub fn sell_soap_in(
        &mut self,
        region: u32,
        kg: f64,
        active_fraction: f64,
        mean_soap_kg_per_mol: f64,
        free_alkali_oh_mol_per_kg: f64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        match self.commit(Command::SellSoap {
            region,
            kg,
            active_fraction,
            mean_soap_kg_per_mol,
            free_alkali_oh_mol_per_kg,
            transport_days,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// MET1d-2: the pig iron market of a region's city (None before the
    /// market started or without a city).
    pub fn pig_iron_view(&self, region: u32) -> Result<Option<PigIronView>, EconomyError> {
        iron_market::view(&self.data, region)
    }

    /// MET1d-2: the quote for selling `kg` of pig iron at a region's city
    /// (by weight; read only).
    pub fn pig_iron_quote_in(&self, region: u32, kg: f64) -> Result<MarketQuote, EconomyError> {
        pig_iron_quote(&self.data, region, kg)
    }

    /// MET2a-2: kilograms of cement copper the outside refiner still takes today.
    pub fn cement_copper_room_kg(&self) -> Result<f64, EconomyError> {
        Ok(copper_market::room_kg(
            &self.data,
            &CopperSaleSettings::bundled()?,
        ))
    }

    /// MET2a-2: the price of selling `kg` of a cement copper holding
    /// `copper_fraction` copper (by mass) today.
    pub fn cement_copper_quote_in(
        &self,
        kg: f64,
        copper_fraction: f64,
    ) -> Result<MarketQuote, EconomyError> {
        cement_copper_quote(
            &self.data,
            &CopperSaleSettings::bundled()?,
            kg,
            copper_fraction,
        )
    }

    /// MET2a-2: sell cement copper (holding `copper_fraction` copper) to the
    /// outside refiner; paid on arrival.
    pub fn sell_cement_copper_in(
        &mut self,
        kg: f64,
        copper_fraction: f64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        let settings = CopperSaleSettings::bundled()?;
        match self.commit(Command::SellCementCopper {
            kg,
            copper_fraction,
            transport_days,
            settings,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// ELEC3d: kilograms of anode slime the merchant still takes today.
    pub fn anode_slime_room_kg(&self) -> Result<f64, EconomyError> {
        Ok(copper_trade::room_kg(
            &self.data,
            &SlimeSaleSettings::bundled()?,
        ))
    }

    /// ELEC3d: the price of selling `kg` of anode slime holding `silver_kg` of silver and
    /// `gold_kg` of gold today.
    pub fn anode_slime_quote_in(
        &self,
        kg: f64,
        silver_kg: f64,
        gold_kg: f64,
    ) -> Result<MarketQuote, EconomyError> {
        anode_slime_quote(
            &self.data,
            &SlimeSaleSettings::bundled()?,
            kg,
            silver_kg,
            gold_kg,
        )
    }

    /// ELEC3d: sell anode slime to the merchant; paid on arrival.
    pub fn sell_anode_slime_in(
        &mut self,
        kg: f64,
        silver_kg: f64,
        gold_kg: f64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        let settings = SlimeSaleSettings::bundled()?;
        match self.commit(Command::SellAnodeSlime {
            kg,
            silver_kg,
            gold_kg,
            transport_days,
            settings,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// MET3b-2: kilograms of silver the region's mint still takes today.
    pub fn mint_room_kg(&self, region: u32) -> Result<f64, EconomyError> {
        silver_trade::room_kg(&self.data, &MintSettings::bundled()?, region)
    }

    /// MET3b-2: the price the mint pays for a lot of `kg` holding `silver_kg` of silver and
    /// `gold_kg` of gold today.
    pub fn silver_bullion_quote_in(
        &self,
        region: u32,
        kg: f64,
        silver_kg: f64,
        gold_kg: f64,
    ) -> Result<MarketQuote, EconomyError> {
        let settings = MintSettings::bundled()?;
        let (base_price_per_kg, coefficient) =
            silver_trade::quote(&self.data, &settings, region, kg, silver_kg, gold_kg)?;
        let value = base_price_per_kg * kg * coefficient;
        require(
            value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
            "invalid market valuation",
        )?;
        let exact = |value: f64| InspectionValue {
            value,
            resolution: 0.0,
            standard_uncertainty: 0.0,
            maximum_error: 0.0,
        };
        Ok(MarketQuote {
            component: silver_trade::COMPONENT.into(),
            mass_kg: exact(kg),
            purity: exact(1.0),
            quality_coefficient: 1.0,
            base_price_per_kg,
            demand_price_coefficient: coefficient,
            amount: value.floor() as u64,
            transport_days: 0,
        })
    }

    /// MET3b-2: sell silver bullion to a region's mint; paid on arrival.
    pub fn sell_silver_bullion_in(
        &mut self,
        region: u32,
        kg: f64,
        silver_kg: f64,
        gold_kg: f64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        let settings = MintSettings::bundled()?;
        match self.commit(Command::SellSilverBullion {
            region,
            kg,
            silver_kg,
            gold_kg,
            transport_days,
            settings,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// ECON5: the terms today at which a region's merchant buys a raw good.
    pub fn raw_terms_in(&self, region: u32, code: &str) -> Result<RawTerms, EconomyError> {
        raw_sale::terms(&self.data, region, code)
    }

    /// ECON5: the counted kg a region's merchant still takes this year.
    pub fn raw_room_kg(&self, region: u32, terms: &RawTerms) -> f64 {
        raw_sale::room_kg(&self.data, region, terms)
    }

    /// ECON5: the offer today for a lot of `lot_kg` holding `counted_kg`
    /// (within the room).
    pub fn raw_offer_in(
        &self,
        region: u32,
        terms: &RawTerms,
        lot_kg: f64,
        counted_kg: f64,
    ) -> Result<RawOffer, EconomyError> {
        raw_sale::offer(&self.data, region, terms, lot_kg, counted_kg)
    }

    /// ECON5: what the merchants of a region bought of a good's pool.
    pub fn raw_sold_in(&self, region: u32, pool: &str) -> Option<RawSaleState> {
        self.data
            .state
            .market
            .as_ref()?
            .raw_sales
            .get(&format!("{region}/{pool}"))
            .cloned()
    }

    /// ECON5: sell a raw good to a region's merchant; paid on arrival.
    pub fn sell_raw_in(
        &mut self,
        region: u32,
        code: &str,
        lot_kg: f64,
        counted_kg: f64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        let terms = self.raw_terms_in(region, code)?;
        match self.commit(Command::SellRaw {
            region,
            code: code.into(),
            lot_kg,
            counted_kg,
            transport_days,
            terms,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// MET2b-3: kilograms of blister copper the merchant still takes today.
    pub fn blister_copper_room_kg(&self) -> Result<f64, EconomyError> {
        Ok(copper_trade::blister_room_kg(
            &self.data,
            &BlisterSaleSettings::bundled()?,
        ))
    }

    /// MET2b-3: the price of selling `kg` of blister copper holding the given metals today.
    pub fn blister_copper_quote_in(
        &self,
        kg: f64,
        copper_kg: f64,
        silver_kg: f64,
        gold_kg: f64,
    ) -> Result<MarketQuote, EconomyError> {
        blister_copper_quote(
            &self.data,
            &BlisterSaleSettings::bundled()?,
            kg,
            copper_kg,
            silver_kg,
            gold_kg,
        )
    }

    /// MET2b-3: sell blister copper to the merchant; paid on arrival.
    pub fn sell_blister_copper_in(
        &mut self,
        kg: f64,
        copper_kg: f64,
        silver_kg: f64,
        gold_kg: f64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        let settings = BlisterSaleSettings::bundled()?;
        match self.commit(Command::SellBlisterCopper {
            kg,
            copper_kg,
            silver_kg,
            gold_kg,
            transport_days,
            settings,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// MET1d-2: sell `kg` of pig iron at a region's city; paid on arrival.
    pub fn sell_pig_iron_in(
        &mut self,
        region: u32,
        kg: f64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        match self.commit(Command::SellPigIron {
            region,
            kg,
            transport_days,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// HP1d: the price of selling `micrograms` of pure ammonia at a region's
    /// city (the merchant chemical markets must have started).
    pub fn ammonia_quote_in(
        &self,
        region: u32,
        micrograms: u64,
    ) -> Result<MarketQuote, EconomyError> {
        ammonia_quote(&self.data, region, micrograms)
    }

    /// HP1d: sell it; paid on arrival.
    pub fn sell_ammonia_in(
        &mut self,
        region: u32,
        micrograms: u64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        match self.commit(Command::SellAmmonia {
            region,
            micrograms,
            transport_days,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// ECON4d: start the new method of the three basic chemicals in a new
    /// game (with the bundled settings, captured in one replayed command).
    /// Returns whether it started; a game without the demand model or that
    /// has it already is unchanged. An older save is never given it.
    pub fn adopt_new_methods(&mut self) -> Result<bool, EconomyError> {
        if self.data.state.market.is_none() || new_method::started(&self.data) {
            return Ok(false);
        }
        self.commit(Command::AdoptNewMethods {
            settings: NewMethodSettings::bundled()?,
        })?;
        Ok(true)
    }

    /// PH1c: the phase limits of this game (None: it has none).
    pub fn society_scale(&self) -> Option<SocietyScale> {
        self.data.state.market.as_ref().and_then(|m| m.society)
    }

    /// PH1c: turn the phase limits on, or record a new phase or revised phase
    /// data (one replayed command). Returns whether anything changed.
    pub fn set_society_scale(&mut self, scale: SocietyScale) -> Result<bool, EconomyError> {
        if self.society_scale() == Some(scale) {
            return Ok(false);
        }
        self.commit(Command::SetSocietyScale { scale })?;
        Ok(true)
    }

    /// ECON4d: whether the save has the new methods.
    pub fn new_methods_started(&self) -> bool {
        new_method::started(&self.data)
    }

    /// ECON4d: M, the capacity of the new method in a city, kg a day, of a
    /// market component (`H2SO4`, `Na2CO3`, `caustic_soda`; 0 without it).
    pub fn new_method_capacity_kg(&self, region: u32, component: &str) -> f64 {
        new_method::capacity_kg(&self.data, region, component)
    }

    /// ECON4e: what the market screen shows of the new methods in a city (None:
    /// the save has none, so no new rows).
    pub fn new_method_view(&self, region: u32) -> Option<NewMethodView> {
        econ4e::view(&self.data, region)
    }

    /// ECON4d: the day's prices of the three basic chemicals in a city against
    /// the base era's (None: the save has no new methods or the city no markets).
    pub fn basic_price_index(&self, region: u32) -> Option<BasicIndex> {
        new_method::basic_index(&self.data, region)
    }

    /// HP1e-2: start the nitric acid market if the merchant chemical markets
    /// run and it has not started. Returns whether it started.
    pub fn ensure_nitric_market(&mut self) -> Result<bool, EconomyError> {
        if !self.chemical_markets_started() || chemical_market::nitric_started(&self.data) {
            return Ok(false);
        }
        self.commit(Command::AdoptNitricMarket {
            settings: chemical_market::bundled_nitric_settings()?,
        })?;
        Ok(true)
    }

    /// HP1e-2: the price of selling `micrograms` of pure HNO3 at a region's
    /// city (the nitric acid market must have started).
    pub fn nitric_acid_quote_in(
        &self,
        region: u32,
        micrograms: u64,
    ) -> Result<MarketQuote, EconomyError> {
        nitric_quote(&self.data, region, micrograms)
    }

    /// HP1e-2: sell it; paid on arrival.
    pub fn sell_nitric_acid_in(
        &mut self,
        region: u32,
        micrograms: u64,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        match self.commit(Command::SellNitricAcid {
            region,
            micrograms,
            transport_days,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// ACID2d-1: initialize or update fertilizer markets and soil profiles across
    /// all open regions (used when migrating older saves or custom planet configs).
    pub fn ensure_fertilizer_markets(
        &mut self,
        soil_by_region: BTreeMap<u32, RegionSoilProfile>,
    ) -> Result<bool, EconomyError> {
        if self.data.state.market.is_none() {
            return Ok(false);
        }
        let mut probe = self.data.clone();
        if !fertilizer_market::ensure_markets(&mut probe, soil_by_region.clone())? {
            return Ok(false);
        }
        self.commit(Command::EnsureFertilizerMarkets {
            soil_by_region: soil_by_region.into_iter().collect(),
        })?;
        Ok(true)
    }

    /// ACID2d-1: whether the regional fertilizer market has started.
    pub fn fertilizer_market_started(&self) -> bool {
        fertilizer_market::adopted(&self.data)
    }

    /// ACID2d-1: inspect region `region`'s fertilizer sub-markets, soil weights,
    /// arable area, and standing feedstock purchase pools.
    pub fn fertilizer_view(
        &self,
        region: u32,
    ) -> Result<Option<FertilizerMarketView>, EconomyError> {
        fertilizer_market::view(&self.data, region)
    }

    /// ACID2d-1: quote selling a physical fertilizer lot at region `region`'s city market.
    pub fn fertilizer_quote_lot_in(
        &self,
        region: u32,
        lot: &chemifacta_core::metallurgy::lot::Lot,
    ) -> Result<FertilizerQuote, EconomyError> {
        let fert = self
            .data
            .state
            .market
            .as_ref()
            .and_then(|m| m.fertilizer.as_ref())
            .ok_or_else(|| EconomyError::Invalid("fertilizer market not started".into()))?;
        let elements = chemifacta_core::element::ElementTable::builtin()
            .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        let assay = lot_nutrients(lot, &fert.settings, &elements)?;
        fertilizer_market::quote(
            &self.data,
            region,
            assay.total_mass_kg,
            assay.effective_n_kg,
            assay.effective_p2o5_kg,
            assay.effective_k2o_kg,
        )
    }

    /// ACID2d-1: quote selling explicit effective nutrient masses (kg) at `region`.
    pub fn fertilizer_quote_in(
        &self,
        region: u32,
        total_mass_kg: f64,
        effective_n_kg: f64,
        effective_p2o5_kg: f64,
        effective_k2o_kg: f64,
    ) -> Result<FertilizerQuote, EconomyError> {
        fertilizer_market::quote(
            &self.data,
            region,
            total_mass_kg,
            effective_n_kg,
            effective_p2o5_kg,
            effective_k2o_kg,
        )
    }

    /// ACID2d-1: configure standing daily purchase rate (kg/day) of phosphate rock
    /// (port region R2) or urban bone ash.
    pub fn set_fertilizer_feed_order(
        &mut self,
        region: u32,
        feedstock: FertilizerFeedstock,
        kg_per_day: f64,
    ) -> Result<(), EconomyError> {
        self.commit(Command::SetFertilizerFeedOrder {
            region,
            feedstock,
            kg_per_day,
        })?;
        Ok(())
    }

    /// ACID2d-1: sell a physical fertilizer lot at region `region`'s city market.
    pub fn sell_fertilizer_lot_in(
        &mut self,
        region: u32,
        lot: &chemifacta_core::metallurgy::lot::Lot,
        transport_days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        let fq = self.fertilizer_quote_lot_in(region, lot)?;
        match self.commit(Command::SellFertilizer {
            region,
            total_mass_kg: fq.total_mass_kg,
            effective_n_kg: fq.effective_n_kg,
            effective_p2o5_kg: fq.effective_p2o5_kg,
            effective_k2o_kg: fq.effective_k2o_kg,
            transport_days,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// ECON1b: whether `ensure_residual_market` would start model A (a save
    /// with the demand model that began with P7).
    pub fn residual_market_pending(&self) -> bool {
        self.data
            .state
            .market
            .as_ref()
            .is_some_and(|m| m.residual.is_none())
    }

    /// ECON1b: the shared remote market of `component` (None: P7, where each
    /// merchant pays its fixed price).
    pub fn remote_market_view(&self, component: &str) -> Option<RemoteMarketView> {
        market::remote_view(&self.data, component)
    }

    /// Whether `region` has a market: the founding region always does.
    pub fn has_city_market(&self, region: u32) -> bool {
        region == 1 || self.data.state.cities.contains_key(&region)
    }

    /// Market of a planet region's city; region 1 is `market_view`.
    pub fn market_view_in(&self, region: u32) -> Result<Vec<MarketView>, EconomyError> {
        if region == 1 {
            return Ok(self.market_view());
        }
        market::city_views(&self.data, region)
    }

    /// Merchant of a planet region's city; region 1 is `export_view`.
    pub fn export_view_in(&self, region: u32) -> Result<Vec<ExportView>, EconomyError> {
        if region == 1 {
            return Ok(self.export_view());
        }
        export::city_views(&self.data, region)
    }

    /// `market_quote` at a planet region's city market (region 1: the same).
    pub fn market_quote_in(
        &self,
        region: u32,
        component: &str,
        material: &Vessel,
    ) -> Result<MarketQuote, EconomyError> {
        if region == 1 {
            return self.market_quote(component, material);
        }
        city_quote(&self.data, region, component, &material.inventory)
    }

    /// `sell_to_market_with_transport_days` at a region's city (region 1: the same).
    pub fn sell_to_market_in(
        &mut self,
        region: u32,
        component: &str,
        material: &Vessel,
        days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        if region == 1 {
            return self.sell_to_market_with_transport_days(component, material, days);
        }
        match self.commit(Command::Sell {
            component: component.into(),
            inventory: material.inventory.clone(),
            transport_days: Some(days),
            region: Some(region),
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// `export_quote` at a region's city merchant (region 1: the same).
    pub fn export_quote_in(
        &self,
        region: u32,
        component: &str,
        material: &Vessel,
    ) -> Result<MarketQuote, EconomyError> {
        if region == 1 {
            return self.export_quote(component, material);
        }
        city_export_quote(&self.data, region, component, &material.inventory)
    }

    /// `sell_to_export_with_transport_days` at a region's city merchant.
    pub fn sell_to_export_in(
        &mut self,
        region: u32,
        component: &str,
        material: &Vessel,
        days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        if region == 1 {
            return self.sell_to_export_with_transport_days(component, material, days);
        }
        match self.commit(Command::Export {
            component: component.into(),
            inventory: material.inventory.clone(),
            transport_days: days,
            settings: None,
            region: Some(region),
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    pub fn accept_order(&mut self, id: &str) -> Result<OrderView, EconomyError> {
        match self.commit(Command::Accept { id: id.into() })? {
            ResultData::Order(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    pub fn decline_order(&mut self, id: &str) -> Result<OrderView, EconomyError> {
        match self.commit(Command::Decline { id: id.into() })? {
            ResultData::Order(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// Assesses the whole dry lot. Success rewards once and tells the caller to
    /// consume it; caller owns inventory and must commit both states together.
    pub fn submit_order(
        &mut self,
        id: &str,
        material: &Vessel,
    ) -> Result<OrderSubmissionReport, EconomyError> {
        self.submit_order_in(id, material, 1)
    }

    /// Deliver a lot held in planet region `region` (W3). An order is
    /// delivered only in its city's region (`OrderView::region`); a lot from
    /// another region is refused without an inspection or any state change.
    pub fn submit_order_in(
        &mut self,
        id: &str,
        material: &Vessel,
        region: u32,
    ) -> Result<OrderSubmissionReport, EconomyError> {
        match self.commit(Command::Submit {
            id: id.into(),
            inventory: material.inventory.clone(),
            region: (region != 1).then_some(region),
        })? {
            ResultData::Submission(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    pub fn labor_quote(&self, equipment_count: u64) -> Result<u64, EconomyError> {
        equipment_count
            .checked_mul(self.data.config.labor_per_equipment_day)
            .filter(|n| *n <= MAX_MONEY)
            .ok_or(EconomyError::Overflow)
    }

    pub fn advance_day(&mut self, equipment_count: u64) -> Result<DayReport, EconomyError> {
        self.advance_day_reserving(equipment_count, 0)
    }

    /// Advance day while reserving `reserved_silver` for regional day charges
    /// booked immediately after in `RegionalIndustry::book_days`.
    pub fn advance_day_reserving(
        &mut self,
        equipment_count: u64,
        reserved_silver: u64,
    ) -> Result<DayReport, EconomyError> {
        let needs_reserve = soap_market::adopted(&self.data)
            || fertilizer_market::has_active_orders(&self.data)
            || rubber_import::view(&self.data).is_some_and(|r| r.order_kg_per_day > 0.0)
            || milk_supply::has_active_orders(&self.data)
            || crop_supply::has_active_orders(&self.data)
            || animal_supply::has_active_orders(&self.data);
        let cmd = if reserved_silver == 0 || !needs_reserve {
            Command::AdvanceDay { equipment_count }
        } else {
            Command::AdvanceDayReserved {
                equipment_count,
                reserved_silver,
            }
        };
        match self.commit(cmd)? {
            ResultData::Day(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    pub fn expense(
        &mut self,
        category: LedgerCategory,
        amount: u64,
        description: &str,
    ) -> Result<LedgerEntry, EconomyError> {
        self.post_command(category, amount, description, false)
    }

    pub fn credit(
        &mut self,
        category: LedgerCategory,
        amount: u64,
        description: &str,
    ) -> Result<LedgerEntry, EconomyError> {
        self.post_command(category, amount, description, true)
    }

    /// Expense attributed to a planet region (W1). `LedgerRegion::HOME` is
    /// identical to `expense`.
    pub fn expense_in(
        &mut self,
        category: LedgerCategory,
        amount: u64,
        description: &str,
        region: LedgerRegion,
    ) -> Result<LedgerEntry, EconomyError> {
        self.post_region(category, amount, description, false, region)
    }

    /// Receipt attributed to a planet region (W1).
    pub fn credit_in(
        &mut self,
        category: LedgerCategory,
        amount: u64,
        description: &str,
        region: LedgerRegion,
    ) -> Result<LedgerEntry, EconomyError> {
        self.post_region(category, amount, description, true, region)
    }

    fn post_command(
        &mut self,
        category: LedgerCategory,
        amount: u64,
        description: &str,
        income: bool,
    ) -> Result<LedgerEntry, EconomyError> {
        self.post_region(category, amount, description, income, LedgerRegion::HOME)
    }

    fn post_region(
        &mut self,
        category: LedgerCategory,
        amount: u64,
        description: &str,
        income: bool,
        region: LedgerRegion,
    ) -> Result<LedgerEntry, EconomyError> {
        match self.commit(Command::Post {
            category,
            amount,
            description: description.into(),
            income,
            region,
        })? {
            ResultData::Entry(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    pub fn construction_quote(
        &self,
        dimensions: &Dimensions,
        model: &ProcessModel,
    ) -> Result<u64, EconomyError> {
        self.construction_cost(dimensions.equipment_cost(model)?)
    }

    /// BAL2 calibrates M7's dimensional power law in economic data; physical
    /// parameters and the process model's legacy diagnostic currency stay intact.
    pub fn construction_cost(&self, raw_m7_cost: f64) -> Result<u64, EconomyError> {
        let calibration = chemifacta_industry::capital::CapitalSettings::bundled()
            .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        rounded_cost(
            calibration
                .cost(raw_m7_cost)
                .map_err(|e| EconomyError::Invalid(e.to_string()))?,
        )
    }

    pub fn charge_construction(
        &mut self,
        dimensions: &Dimensions,
        model: &ProcessModel,
        description: &str,
    ) -> Result<LedgerEntry, EconomyError> {
        let amount = self.construction_quote(dimensions, model)?;
        self.expense(LedgerCategory::Construction, amount, description)
    }

    pub fn charge_operating(&mut self, item: &str, kg: f64) -> Result<LedgerEntry, EconomyError> {
        let price = operating_price(&self.data, item)?;
        let amount = quantity_cost(kg, price)?;
        self.expense(LedgerCategory::FuelAndRawMaterial, amount, item)
    }

    pub fn charge_reagent(&mut self, formula: &str, mol: f64) -> Result<LedgerEntry, EconomyError> {
        let price = reagent_price(&self.data, formula)?;
        let amount = quantity_cost(mol, price)?;
        self.expense(LedgerCategory::Reagent, amount, formula)
    }

    /// CH1b (CH1c1.md §12): the reagents of one bench operation, charged at
    /// the configured unit prices (silver/mol). Zero amounts are skipped.
    /// All entries or none.
    pub fn charge_sulfuric_reagents(
        &mut self,
        used: &[(String, f64)],
    ) -> Result<Vec<LedgerEntry>, EconomyError> {
        let mut next = self.clone();
        let mut entries = Vec::new();
        for (formula, mol) in used {
            require(mol.is_finite() && *mol >= 0.0, "reagent amount")?;
            if *mol > 0.0 {
                entries.push(next.charge_reagent(formula, *mol)?);
            }
        }
        *self = next;
        Ok(entries)
    }

    /// CH1b (CH1c1.md §12): the raw materials of one pilot run (formula,
    /// mol), charged per kg at the operating prices of the raw materials,
    /// not as reagents: S `sulfur`, FeS2 `pyrite`, NaNO3 `nitre`, H2SO4
    /// `sulfuric_acid`, H2O `water`. All entries or none.
    pub fn charge_pilot_materials(
        &mut self,
        used: &[(String, f64)],
    ) -> Result<Vec<LedgerEntry>, EconomyError> {
        let elements = chemifacta_core::element::ElementTable::builtin()
            .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        let mut next = self.clone();
        let mut entries = Vec::new();
        for (formula, mol) in used {
            require(mol.is_finite() && *mol >= 0.0, "raw material amount")?;
            if *mol == 0.0 {
                continue;
            }
            let item = match formula.as_str() {
                "S" => "sulfur",
                "FeS2" => "pyrite",
                "NaNO3" => "nitre",
                "H2SO4" => "sulfuric_acid",
                "H2O" => "water",
                _ => return Err(EconomyError::UnknownPrice(formula.clone())),
            };
            let kg = mol
                * config::parse_formula(formula)?
                    .molar_mass(&elements)
                    .map_err(|e| EconomyError::Invalid(e.to_string()))?
                    .0;
            entries.push(next.charge_operating(item, kg)?);
        }
        *self = next;
        Ok(entries)
    }

    /// CH1b: the components this save's markets trade (saves before CH1b:
    /// salt and soda ash only).
    pub fn market_components(&self) -> Vec<String> {
        self.data
            .config
            .market
            .as_ref()
            .map(|m| m.products.iter().map(|p| p.component.clone()).collect())
            .unwrap_or_default()
    }

    pub fn charge_survey(&mut self) -> Result<LedgerEntry, EconomyError> {
        self.charge_survey_in(LedgerRegion::HOME)
    }

    /// Regional survey fee booked to a planet region (W1).
    pub fn charge_survey_in(&mut self, region: LedgerRegion) -> Result<LedgerEntry, EconomyError> {
        self.expense_in(
            LedgerCategory::Survey,
            self.data.config.survey_fee,
            saved::LEDGER_SURVEY,
            region,
        )
    }

    /// Non-mutating, reproducible client-assay quote. Only measured mass and
    /// measured requested-component purity contribute to the provisional price.
    pub fn market_quote(
        &self,
        component: &str,
        material: &Vessel,
    ) -> Result<MarketQuote, EconomyError> {
        quote(&self.data, component, &material.inventory)
    }

    /// Caller consumes the whole lot on success. Payment is scheduled for its
    /// configured arrival day; it is not credited before transport completes.
    pub fn sell_to_market(
        &mut self,
        component: &str,
        material: &Vessel,
    ) -> Result<MarketSaleReport, EconomyError> {
        self.sell_command(component, material, None)
    }

    /// Uses the caller's actual route duration, stored in the replay command.
    pub fn sell_to_market_with_transport_days(
        &mut self,
        component: &str,
        material: &Vessel,
        days: u64,
    ) -> Result<MarketSaleReport, EconomyError> {
        self.sell_command(component, material, Some(days))
    }

    fn sell_command(
        &mut self,
        component: &str,
        material: &Vessel,
        transport_days: Option<u64>,
    ) -> Result<MarketSaleReport, EconomyError> {
        match self.commit(Command::Sell {
            component: component.into(),
            inventory: material.inventory.clone(),
            transport_days,
            region: None,
        })? {
            ResultData::Sale(v) => Ok(v),
            _ => unreachable!(),
        }
    }

    /// Replays the log from the snapshot (or the initial state) and compares
    /// every saved value; W4 archives also check the snapshot's and the
    /// state's structure (`archive::check_structure`).
    pub fn validate(&self) -> Result<(), EconomyError> {
        match self.data.schema_version {
            LEGACY_SCHEMA => {}
            SCHEMA => archive::check_structure(&self.data)?,
            _ => {
                return Err(EconomyError::Invalid(
                    "unsupported economy save schema".into(),
                ));
            }
        }
        fertilizer_market::validate(&self.data)?;
        let replay = self.replay(true)?;
        require(
            replay == *self,
            "saved economy state differs from deterministic replay",
        )?;
        soap_market::validate(&self.data)?;
        rubber_import::validate(&self.data)?;
        milk_supply::validate(&self.data)?;
        crop_supply::validate(&self.data)?;
        animal_supply::validate(&self.data)
    }

    /// The log replayed from `base` (or the initial state). Snapshots are
    /// off while verifying a snapshot; on for load validation, where taking
    /// one means the log ran past a snapshot day and the archive is invalid.
    fn replay(&self, snapshots: bool) -> Result<Self, EconomyError> {
        let mut replay = Self::with_config(
            self.data.seed,
            self.data.config.clone(),
            self.data.definitions.clone(),
        )?;
        replay.data.schema_version = self.data.schema_version;
        if let Some(base) = &self.data.base {
            replay.data.state = State::clone(base);
            replay.data.base = Some(base.clone());
        }
        for command in self.data.commands.iter() {
            replay.commit_with(command.clone(), snapshots)?;
        }
        Ok(replay)
    }

    /// A schema 2 archive's history, replayed with the current meaning.
    fn migrate(&self) -> Result<Self, EconomyError> {
        let mut config = self.data.config.clone();
        if let Some(m) = &mut config.market
            && m.fertilizer.is_none()
        {
            m.fertilizer = Some(FertilizerMarketSettings::bundled()?);
        }
        let mut current = Self::with_config(self.data.seed, config, self.data.definitions.clone())?;
        for command in self.data.commands.iter() {
            current.commit(command.clone())?;
        }
        Ok(current)
    }

    /// After the day update reaching a snapshot day: replay the log from the
    /// previous snapshot, require the same state, then start the log anew
    /// from this state. On a mismatch nothing changes (the update fails).
    fn take_snapshot(data: &mut SaveData) -> Result<(), EconomyError> {
        let current = Self { data: data.clone() };
        let replay = current.replay(false)?;
        require(
            replay.data.state == data.state,
            "economy state differs from its replay at the snapshot",
        )?;
        data.base = Some(std::sync::Arc::new(data.state.clone()));
        data.commands.clear();
        Ok(())
    }

    fn commit(&mut self, command: Command) -> Result<ResultData, EconomyError> {
        self.commit_with(command, true)
    }

    fn commit_with(
        &mut self,
        command: Command,
        snapshots: bool,
    ) -> Result<ResultData, EconomyError> {
        // Atomic on every failure, including assay RNG, overflow, and ledger.
        if matches!(command, Command::Post { .. }) {
            // A ledger post changes only the balance, the gross totals and the
            // ledger tail (`post_in`). Undo exactly those instead of copying
            // the whole archive: the copy grows with the ledger and the command
            // log and dominated multi-region days (W1.1).
            let undo = PostUndo::capture(&self.data.state);
            let result = match apply(&mut self.data, &command) {
                Ok(result) => result,
                Err(e) => {
                    undo.restore(&mut self.data.state);
                    return Err(e);
                }
            };
            self.data.commands.push(command);
            return Ok(result);
        }
        // W4: the archive is copy-on-write chunks, so this copy no longer
        // grows with the ledger or the log.
        let mut next = self.data.clone();
        let result = apply(&mut next, &command)?;
        let day_update = matches!(
            command,
            Command::AdvanceDay { .. } | Command::AdvanceDayReserved { .. }
        );
        next.commands.push(command);
        if snapshots && day_update && next.schema_version == SCHEMA && snapshot_day(next.state.day)
        {
            Self::take_snapshot(&mut next)?;
        }
        self.data = next;
        Ok(result)
    }
}

/// Everything `Command::Post` may change, recorded before applying it.
struct PostUndo {
    ledger_len: usize,
    funds: u64,
    gross_income: u64,
    gross_expenses: u64,
}

impl PostUndo {
    fn capture(state: &State) -> Self {
        Self {
            ledger_len: state.ledger.details_len(),
            funds: state.funds,
            gross_income: state.gross_income,
            gross_expenses: state.gross_expenses,
        }
    }

    fn restore(self, state: &mut State) {
        state.ledger.truncate_details(self.ledger_len);
        state.funds = self.funds;
        state.gross_income = self.gross_income;
        state.gross_expenses = self.gross_expenses;
    }
}

fn order_index(data: &SaveData, id: &str, required: OrderState) -> Result<usize, EconomyError> {
    let index = data
        .state
        .orders
        .iter()
        .position(|o| o.definition.id == id)
        .ok_or_else(|| EconomyError::UnknownOrder(id.into()))?;
    let state = data.state.orders[index].state;
    if state != required {
        return Err(EconomyError::InvalidOrderState {
            id: id.into(),
            state,
        });
    }
    Ok(index)
}

fn apply(data: &mut SaveData, command: &Command) -> Result<ResultData, EconomyError> {
    match command {
        Command::ConfigureExports { settings } => {
            export::configure(data, settings.clone())?;
            Ok(ResultData::Updated)
        }
        Command::Export {
            component,
            inventory,
            transport_days,
            settings,
            region: Some(region),
        } => {
            require(
                settings.is_none(),
                "city merchants capture settings at opening",
            )?;
            let mut quote = city_export_quote(data, *region, component, inventory)?;
            quote.transport_days = *transport_days;
            export::city_reserve(
                data,
                *region,
                component,
                quote.mass_kg.value.max(0.0) * quote.quality_coefficient,
            )?;
            settle_sale(data, quote, LedgerCategory::Export)
        }
        Command::OpenCityMarket {
            region,
            settings,
            fertilizer_soil,
            soap_hardness_mg_l,
            acid_freight_per_kg,
            milk_profile,
        } => {
            market::open_city(
                data,
                *region,
                settings.clone(),
                fertilizer_soil.clone(),
                *soap_hardness_mg_l,
                *acid_freight_per_kg,
                milk_profile.clone(),
            )?;
            Ok(ResultData::Updated)
        }
        Command::AdoptChemicalMarkets {
            settings,
            acid_freight,
            fertilizer_p2o5_reference_price_per_kg,
        } => {
            chemical_market::adopt(
                data,
                (**settings).clone(),
                acid_freight,
                *fertilizer_p2o5_reference_price_per_kg,
            )?;
            Ok(ResultData::Updated)
        }
        Command::AdoptMerchantPriceReview {
            chemical_settings,
            nitric_outside_annual_cap_kg,
            fertilizer_p2o5_reference_price_per_kg,
        } => {
            chemical_market::adopt_price_review(
                data,
                (**chemical_settings).clone(),
                *nitric_outside_annual_cap_kg,
                *fertilizer_p2o5_reference_price_per_kg,
            )?;
            Ok(ResultData::Updated)
        }
        Command::MerchantPurchase {
            region,
            chemical,
            micrograms,
        } => {
            chemical_market::record_purchase(data, *region, *chemical, *micrograms)?;
            Ok(ResultData::Updated)
        }
        Command::AdoptResidualMarket { settings } => {
            market::adopt_residual(data, settings.clone())?;
            Ok(ResultData::Updated)
        }
        Command::AdoptPigIronMarket { settings } => {
            iron_market::adopt(data, settings.clone())?;
            Ok(ResultData::Updated)
        }
        Command::SellCementCopper {
            kg,
            copper_fraction,
            transport_days,
            settings,
        } => {
            let mut quote = cement_copper_quote(data, settings, *kg, *copper_fraction)?;
            quote.transport_days = *transport_days;
            copper_market::record_sale(data, *kg)?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::SellAnodeSlime {
            kg,
            silver_kg,
            gold_kg,
            transport_days,
            settings,
        } => {
            let mut quote = anode_slime_quote(data, settings, *kg, *silver_kg, *gold_kg)?;
            quote.transport_days = *transport_days;
            copper_trade::record_sale(data, *kg)?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::SellBlisterCopper {
            kg,
            copper_kg,
            silver_kg,
            gold_kg,
            transport_days,
            settings,
        } => {
            let mut quote =
                blister_copper_quote(data, settings, *kg, *copper_kg, *silver_kg, *gold_kg)?;
            quote.transport_days = *transport_days;
            copper_trade::record_blister_sale(data, *kg)?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::SellSilverBullion {
            region,
            kg,
            silver_kg,
            gold_kg,
            transport_days,
            settings,
        } => {
            let (base_price_per_kg, coefficient) =
                silver_trade::quote(data, settings, *region, *kg, *silver_kg, *gold_kg)?;
            let value = base_price_per_kg * kg * coefficient;
            require(
                value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
                "invalid market valuation",
            )?;
            let exact = |value: f64| InspectionValue {
                value,
                resolution: 0.0,
                standard_uncertainty: 0.0,
                maximum_error: 0.0,
            };
            let quote = MarketQuote {
                component: silver_trade::COMPONENT.into(),
                mass_kg: exact(*kg),
                purity: exact(1.0),
                quality_coefficient: 1.0,
                base_price_per_kg,
                demand_price_coefficient: coefficient,
                amount: value.floor() as u64,
                transport_days: *transport_days,
            };
            silver_trade::record_sale(data, *region, *silver_kg)?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::SellPigIron {
            region,
            kg,
            transport_days,
        } => {
            let mut quote = pig_iron_quote(data, *region, *kg)?;
            quote.transport_days = *transport_days;
            iron_market::record_sale(data, *region, *kg)?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::AdoptNitricMarket { settings } => {
            chemical_market::adopt_nitric(data, settings.clone())?;
            Ok(ResultData::Updated)
        }
        Command::AdoptNewMethods { settings } => {
            new_method::adopt(data, settings.clone())?;
            Ok(ResultData::Updated)
        }
        Command::SetSocietyScale { scale } => {
            require(
                scale.phase >= 1 && scale.order_multiplier >= 1,
                "society scale",
            )?;
            let market = data.state.market.as_mut().ok_or_else(|| {
                EconomyError::Invalid("the phase limits need the demand model".into())
            })?;
            require(
                market.society.is_none_or(|old| old.phase <= scale.phase),
                "the phase never goes back",
            )?;
            market.society = Some(*scale);
            Ok(ResultData::Updated)
        }
        Command::SellNitricAcid {
            region,
            micrograms,
            transport_days,
        } => {
            let mut quote = nitric_quote(data, *region, *micrograms)?;
            quote.transport_days = *transport_days;
            chemical_market::record_nitric_sale(data, *region, quote.mass_kg.value)?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::SellAmmonia {
            region,
            micrograms,
            transport_days,
        } => {
            let mut quote = ammonia_quote(data, *region, *micrograms)?;
            quote.transport_days = *transport_days;
            chemical_market::record_sale(data, *region, "NH3", quote.mass_kg.value);
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::AdoptWareMarket { ware, settings } => {
            ceramics_market::adopt(data, *ware, (**settings).clone())?;
            Ok(ResultData::Updated)
        }
        Command::SellWare {
            ware,
            region,
            kg,
            grades,
            transport_days,
        } => {
            let mut quote = ware_quote(data, *ware, *region, *kg, grades)?;
            quote.transport_days = *transport_days;
            let market_kg = match ware {
                Ware::BleachingPowder => {
                    ceramics_market::reference_strength_kg(data, *kg, grades)?.0
                }
                _ => *kg,
            };
            ceramics_market::record_sale(data, *ware, *region, market_kg)?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::EnsureFertilizerMarkets { soil_by_region } => {
            let map: BTreeMap<u32, RegionSoilProfile> = soil_by_region.iter().cloned().collect();
            fertilizer_market::ensure_markets(data, map)?;
            Ok(ResultData::Updated)
        }
        Command::SetFertilizerFeedOrder {
            region,
            feedstock,
            kg_per_day,
        } => {
            fertilizer_market::set_feed_order(data, *region, *feedstock, *kg_per_day)?;
            Ok(ResultData::Updated)
        }
        Command::SellFertilizer {
            region,
            total_mass_kg,
            effective_n_kg,
            effective_p2o5_kg,
            effective_k2o_kg,
            transport_days,
        } => {
            let fq = fertilizer_market::sell(
                data,
                *region,
                *total_mass_kg,
                *effective_n_kg,
                *effective_p2o5_kg,
                *effective_k2o_kg,
            )?;
            let exact = |value: f64| InspectionValue {
                value,
                resolution: 0.0,
                standard_uncertainty: 0.0,
                maximum_error: 0.0,
            };
            let quote = MarketQuote {
                component: saved::LEDGER_FERTILIZER.into(),
                mass_kg: exact(fq.total_mass_kg),
                purity: exact(
                    ((fq.effective_n_kg + fq.effective_p2o5_kg + fq.effective_k2o_kg)
                        / fq.total_mass_kg)
                        .min(1.0),
                ),
                quality_coefficient: 1.0,
                base_price_per_kg: fq.effective_price_per_kg,
                demand_price_coefficient: 1.0,
                amount: fq.silver,
                transport_days: *transport_days,
            };
            if quote.amount == 0 {
                Ok(ResultData::Sale(MarketSaleReport {
                    quote,
                    consume_submission: false,
                    credited_funds: 0,
                    total_funds: data.state.funds,
                    settlement_day: data.state.day,
                }))
            } else {
                settle_sale(data, quote, LedgerCategory::Sale)
            }
        }
        Command::AdoptSoapMarket {
            settings,
            region_hardness_mg_l,
        } => {
            soap_market::adopt(data, settings.clone(), region_hardness_mg_l)?;
            Ok(ResultData::Updated)
        }
        Command::AdoptRubberImport { settings } => {
            rubber_import::adopt(data, settings.clone())?;
            Ok(ResultData::Updated)
        }
        Command::SetRubberOrder { kg_per_day } => {
            rubber_import::set_order(data, *kg_per_day)?;
            Ok(ResultData::Updated)
        }
        Command::AdoptMilkSupply { settings, profiles } => {
            milk_supply::adopt(data, settings.clone(), profiles)?;
            Ok(ResultData::Updated)
        }
        Command::SetMilkOrder { region, kg_per_day } => {
            milk_supply::set_order(data, *region, *kg_per_day)?;
            Ok(ResultData::Updated)
        }
        Command::SetCropOrder {
            region,
            crop,
            kg_per_day,
            climate_zone,
            settings,
        } => {
            crop_supply::set_order(data, *region, crop, *kg_per_day, climate_zone, settings)?;
            Ok(ResultData::Updated)
        }
        Command::SetAnimalOrder {
            region,
            supply,
            kg_per_day,
            settings,
        } => {
            animal_supply::set_order(data, *region, supply, *kg_per_day, settings)?;
            Ok(ResultData::Updated)
        }
        Command::SetSoapFeedOrder {
            region,
            feedstock,
            kg_per_day,
        } => {
            soap_market::set_feed_order(data, *region, *feedstock, *kg_per_day)?;
            Ok(ResultData::Updated)
        }
        Command::UpdateSoapHardness { hardness_mg_l } => {
            for &(region, h) in hardness_mg_l {
                soap_market::set_hardness(data, region, h)?;
            }
            Ok(ResultData::Updated)
        }
        Command::SellSoap {
            region,
            kg,
            active_fraction,
            mean_soap_kg_per_mol,
            free_alkali_oh_mol_per_kg,
            transport_days,
        } => {
            let sq = soap_market::sell(
                data,
                *region,
                *kg,
                *active_fraction,
                *mean_soap_kg_per_mol,
                *free_alkali_oh_mol_per_kg,
            )?;
            let exact = |value: f64| InspectionValue {
                value,
                resolution: 0.0,
                standard_uncertainty: 0.0,
                maximum_error: 0.0,
            };
            let quote = MarketQuote {
                component: saved::LEDGER_SOAP.into(),
                mass_kg: exact(sq.kg),
                purity: exact(sq.active_fraction),
                quality_coefficient: 1.0,
                base_price_per_kg: sq.effective_price_per_kg,
                demand_price_coefficient: 1.0,
                amount: sq.silver,
                transport_days: *transport_days,
            };
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::Export {
            component,
            inventory,
            transport_days,
            settings,
            region: None,
        } => {
            if let Some(settings) = settings {
                require(
                    data.state.exports.is_none(),
                    "export settings already captured",
                )?;
                export::configure(data, settings.clone())?;
            }
            require(
                data.state.exports.is_some(),
                "missing captured export settings",
            )?;
            let mut quote = export_quote(data, component, inventory)?;
            quote.transport_days = *transport_days;
            export::reserve(
                data,
                component,
                quote.mass_kg.value.max(0.0) * quote.quality_coefficient,
            )?;
            settle_sale(data, quote, LedgerCategory::Export)
        }
        Command::Borrow { kind } => Ok(ResultData::Loan(loan::borrow(data, kind)?)),
        Command::RepayLoan { kind } => Ok(ResultData::LoanRepayment(loan::repay(data, kind)?)),
        Command::MarketPopulation { population } => {
            require(
                *population > 0 && *population <= 1_000_000_000,
                "invalid city population",
            )?;
            let market = data.state.market.as_mut().ok_or_else(|| {
                EconomyError::Invalid("legacy market has no population model".into())
            })?;
            market.population = *population;
            Ok(ResultData::Updated)
        }
        Command::Accept { id } => {
            let index = order_index(data, id, OrderState::Offered)?;
            let order = &mut data.state.orders[index];
            let deadline = data
                .state
                .day
                .checked_add(order.definition.deadline_days)
                .ok_or(EconomyError::Overflow)?;
            order.state = OrderState::Accepted;
            order.accepted_day = Some(data.state.day);
            order.deadline_day = Some(deadline);
            Ok(ResultData::Order(order.view(data.state.day)))
        }
        Command::Decline { id } => {
            let index = order_index(data, id, OrderState::Offered)?;
            let order = &mut data.state.orders[index];
            order.state = OrderState::Declined;
            Ok(ResultData::Order(order.view(data.state.day)))
        }
        Command::Submit {
            id,
            inventory,
            region,
        } => {
            let index = order_index(data, id, OrderState::Accepted)?;
            let order_region = market::order_region(&data.state.orders[index]);
            let from = region.unwrap_or(1);
            require(
                region.is_none_or(|n| n >= 2),
                "submission region must be omitted for the founding region",
            )?;
            if order_region != from {
                return Err(EconomyError::OrderRegion {
                    id: id.clone(),
                    order_region,
                    region: from,
                });
            }
            let inspection = data.state.orders[index]
                .session
                .submit(&vessel(inventory))?;
            let mut credited_funds = 0;
            if inspection.passed {
                credited_funds = data.state.orders[index].definition.reward;
                let title = data.state.orders[index].definition.title.clone();
                post(
                    &mut data.state,
                    LedgerCategory::OrderReward,
                    credited_funds,
                    &title,
                    true,
                )?;
                data.state.orders[index].state = OrderState::Delivered;
                let component = data.state.orders[index].definition.component.clone();
                let delivered = inspection.mass_kg.value.max(0.0)
                    * inspection.nacl_mass_fraction.value.clamp(0.0, 1.0);
                if order_region == 1 {
                    market::record_supply(data, &component, delivered)?;
                } else {
                    market::record_city_supply(data, order_region, &component, delivered)?;
                }
            }
            Ok(ResultData::Submission(OrderSubmissionReport {
                order_id: id.clone(),
                consume_submission: inspection.passed,
                inspection,
                credited_funds,
                total_funds: data.state.funds,
            }))
        }
        Command::Post {
            category,
            amount,
            description,
            income,
            region,
        } => {
            require(
                !category.loan_only(),
                "loan ledger categories require a loan command",
            )?;
            region.validate()?;
            Ok(ResultData::Entry(post_in(
                &mut data.state,
                *category,
                *amount,
                description,
                *income,
                *region,
            )?))
        }
        Command::AdvanceDay { equipment_count } => apply_advance_day(data, *equipment_count, 0),
        Command::AdvanceDayReserved {
            equipment_count,
            reserved_silver,
        } => apply_advance_day(data, *equipment_count, *reserved_silver),
        Command::SellRaw {
            region,
            code,
            lot_kg,
            counted_kg,
            transport_days,
            terms,
        } => {
            let offer = raw_sale::offer(data, *region, terms, *lot_kg, *counted_kg)?;
            raw_sale::record(data, *region, terms, *counted_kg)?;
            let exact = |value: f64| InspectionValue {
                value,
                resolution: 0.0,
                standard_uncertainty: 0.0,
                maximum_error: 0.0,
            };
            let quote = MarketQuote {
                component: format!("raw:{code}"),
                mass_kg: exact(*lot_kg),
                purity: exact(1.0),
                quality_coefficient: 1.0,
                base_price_per_kg: terms.price_per_kg,
                demand_price_coefficient: offer.coefficient,
                amount: offer.amount,
                transport_days: *transport_days,
            };
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::Sell {
            component,
            inventory,
            transport_days,
            region: Some(region),
        } => {
            let mut quote = city_quote(data, *region, component, inventory)?;
            if let Some(days) = transport_days {
                quote.transport_days = *days;
            }
            market::record_city_supply(
                data,
                *region,
                component,
                quote.mass_kg.value.max(0.0) * quote.quality_coefficient,
            )?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
        Command::Sell {
            component,
            inventory,
            transport_days,
            region: None,
        } => {
            let mut quote = quote(data, component, inventory)?;
            if let Some(days) = transport_days {
                quote.transport_days = *days;
            }
            market::record_supply(
                data,
                component,
                quote.mass_kg.value.max(0.0) * quote.quality_coefficient,
            )?;
            settle_sale(data, quote, LedgerCategory::Sale)
        }
    }
}

fn apply_advance_day(
    data: &mut SaveData,
    equipment_count: u64,
    reserved_silver: u64,
) -> Result<ResultData, EconomyError> {
    let day = data
        .state
        .day
        .checked_add(1)
        .ok_or(EconomyError::Overflow)?;
    let labor_cost = equipment_count
        .checked_mul(data.config.labor_per_equipment_day)
        .filter(|v| *v <= MAX_MONEY)
        .ok_or(EconomyError::Overflow)?;
    data.state.day = day;
    let mut still_pending = Vec::new();
    for sale in std::mem::take(&mut data.state.pending_sales) {
        if sale.arrival_day <= day {
            post(
                &mut data.state,
                sale.category,
                sale.amount,
                &sale.component,
                true,
            )?;
        } else {
            still_pending.push(sale);
        }
    }
    data.state.pending_sales = still_pending;
    let loan_payments = loan::advance(data)?;
    let labor_paid = labor_cost <= data.state.funds;
    if labor_paid && labor_cost > 0 {
        post(
            &mut data.state,
            LedgerCategory::Labor,
            labor_cost,
            saved::LEDGER_LABOR,
            false,
        )?;
    }
    let mut expired_orders = vec![];
    for order in &mut data.state.orders {
        if order.state == OrderState::Accepted && order.deadline_day.is_some_and(|d| day > d) {
            order.state = OrderState::Expired;
            expired_orders.push(order.definition.id.clone());
        }
    }
    market::advance(data)?;
    market::advance_cities(data)?;
    market::advance_remote(data);
    export::advance(data);
    let fertilizer_deliveries = fertilizer_market::advance_day(data, reserved_silver)?;
    for delivery in &fertilizer_deliveries {
        let region = LedgerRegion {
            region: delivery.region,
            destination: None,
        };
        post_in(
            &mut data.state,
            LedgerCategory::FuelAndRawMaterial,
            delivery.spent_silver,
            saved::fertilizer_feedstock(delivery.feedstock),
            false,
            region,
        )?;
    }
    let feedstock_deliveries = soap_market::advance_day(data, reserved_silver)?;
    for delivery in &feedstock_deliveries {
        let desc = match delivery.feedstock {
            Feedstock::Tallow => saved::LEDGER_TALLOW,
            Feedstock::CoconutOil => saved::LEDGER_COCONUT_OIL,
        };
        let region = LedgerRegion {
            region: delivery.region,
            destination: None,
        };
        post_in(
            &mut data.state,
            LedgerCategory::FuelAndRawMaterial,
            delivery.spent_silver,
            desc,
            false,
            region,
        )?;
    }
    let rubber_delivery = rubber_import::advance_day(data, reserved_silver)?;
    if let Some(delivery) = &rubber_delivery {
        let region = LedgerRegion {
            region: delivery.region,
            destination: None,
        };
        post_in(
            &mut data.state,
            LedgerCategory::FuelAndRawMaterial,
            delivery.spent_silver,
            saved::LEDGER_CRUDE_RUBBER,
            false,
            region,
        )?;
    }
    let milk_deliveries = milk_supply::advance_day(data, reserved_silver)?;
    for delivery in &milk_deliveries {
        let region = LedgerRegion {
            region: delivery.region,
            destination: None,
        };
        post_in(
            &mut data.state,
            LedgerCategory::FuelAndRawMaterial,
            delivery.spent_silver,
            saved::LEDGER_SKIM_MILK,
            false,
            region,
        )?;
    }
    let crop_deliveries = crop_supply::advance_day(data, reserved_silver)?;
    for delivery in &crop_deliveries {
        let region = LedgerRegion {
            region: delivery.region,
            destination: None,
        };
        post_in(
            &mut data.state,
            LedgerCategory::FuelAndRawMaterial,
            delivery.spent_silver,
            saved::LEDGER_CROPS,
            false,
            region,
        )?;
    }
    let animal_deliveries = animal_supply::advance_day(data, reserved_silver)?;
    for delivery in &animal_deliveries {
        let region = LedgerRegion {
            region: delivery.region,
            destination: None,
        };
        post_in(
            &mut data.state,
            LedgerCategory::FuelAndRawMaterial,
            delivery.spent_silver,
            saved::LEDGER_ANIMAL_SUPPLIES,
            false,
            region,
        )?;
    }
    data.state.generator.last_processed_day = day;
    if data.schema_version == SCHEMA {
        // W4: entries older than DETAIL_DAYS join their month's row.
        data.state
            .ledger
            .summarize_through(ledger::summary_cutoff(day), data.config.days_per_month)?;
    }
    Ok(ResultData::Day(DayReport {
        day,
        labor_cost,
        labor_paid,
        total_funds: data.state.funds,
        expired_orders,
        loan_payments,
        fertilizer_deliveries,
        feedstock_deliveries,
        rubber_delivery,
        milk_deliveries,
        crop_deliveries,
        animal_deliveries,
    }))
}

fn settle_sale(
    data: &mut SaveData,
    quote: MarketQuote,
    category: LedgerCategory,
) -> Result<ResultData, EconomyError> {
    require(quote.amount > 0, "market quote rounds to zero")?;
    let settlement_day = data
        .state
        .day
        .checked_add(quote.transport_days)
        .ok_or(EconomyError::Overflow)?;
    // Reserve gross credit capacity at dispatch so arrival cannot overflow.
    let reserved = data
        .state
        .pending_sales
        .iter()
        .try_fold(data.state.gross_income, |sum, sale| {
            sum.checked_add(sale.amount).ok_or(EconomyError::Overflow)
        })?;
    let pending = reserved - data.state.gross_income;
    require(
        reserved
            .checked_add(quote.amount)
            .is_some_and(|n| n <= MAX_MONEY)
            && data
                .state
                .funds
                .checked_add(pending)
                .and_then(|n| n.checked_add(quote.amount))
                .is_some_and(|n| n <= MAX_MONEY),
        "market receipt would exceed monetary range",
    )?;
    let credited_funds = if quote.transport_days == 0 {
        post(
            &mut data.state,
            category,
            quote.amount,
            &quote.component,
            true,
        )?;
        quote.amount
    } else {
        data.state.pending_sales.push(PendingSale {
            arrival_day: settlement_day,
            amount: quote.amount,
            component: quote.component.clone(),
            category,
        });
        0
    };
    Ok(ResultData::Sale(MarketSaleReport {
        quote,
        consume_submission: true,
        credited_funds,
        total_funds: data.state.funds,
        settlement_day,
    }))
}

fn post(
    state: &mut State,
    category: LedgerCategory,
    amount: u64,
    description: &str,
    income: bool,
) -> Result<LedgerEntry, EconomyError> {
    post_in(
        state,
        category,
        amount,
        description,
        income,
        LedgerRegion::HOME,
    )
}

/// Changes only `funds`, the gross totals and the ledger tail; `PostUndo`
/// restores exactly these when a `Command::Post` fails. Keep them in step.
fn post_in(
    state: &mut State,
    category: LedgerCategory,
    amount: u64,
    description: &str,
    income: bool,
    region: LedgerRegion,
) -> Result<LedgerEntry, EconomyError> {
    require(
        category.income() == income,
        "ledger category has wrong income/expense direction",
    )?;
    require(!description.trim().is_empty(), "empty ledger description")?;
    require(amount > 0 && amount <= MAX_MONEY, "invalid ledger amount")?;
    if income {
        let reserved = state.pending_sales.iter().try_fold(0_u64, |sum, sale| {
            sum.checked_add(sale.amount).ok_or(EconomyError::Overflow)
        })?;
        // Other credits cannot consume capacity promised to in-transit sales.
        for used in [state.funds, state.gross_income] {
            used.checked_add(reserved)
                .and_then(|n| n.checked_add(amount))
                .filter(|n| *n <= MAX_MONEY)
                .ok_or(EconomyError::Overflow)?;
        }
    }
    let balance = if income {
        state
            .funds
            .checked_add(amount)
            .filter(|n| *n <= MAX_MONEY)
            .ok_or(EconomyError::Overflow)?
    } else {
        state
            .funds
            .checked_sub(amount)
            .ok_or(EconomyError::InsufficientFunds {
                required: amount,
                available: state.funds,
            })?
    };
    let gross = if income {
        state.gross_income
    } else {
        state.gross_expenses
    }
    .checked_add(amount)
    .filter(|n| *n <= MAX_MONEY)
    .ok_or(EconomyError::Overflow)?;
    if income {
        state.gross_income = gross;
    } else {
        state.gross_expenses = gross;
    }
    state.funds = balance;
    let entry = LedgerEntry {
        day: state.day,
        category,
        description: description.into(),
        amount: if income {
            amount as i64
        } else {
            -(amount as i64)
        },
        balance,
        region,
        summary: None,
    };
    state.ledger.push(entry.clone());
    Ok(entry)
}

fn vessel(inventory: &[ChemicalAmount]) -> Vessel {
    let mut vessel = Vessel::empty(VesselSpec::beaker(0.001));
    vessel.inventory = inventory.to_vec();
    vessel
}

/// The buyer's reading of a lot: its mass and the mass fraction of
/// `component`. Salt and soda ash: the order client's dry-solid inspection
/// (M6). CH1b: sulfuric acid is a liquid; the buyer weighs the whole lot and
/// reads its H2SO4 strength with the same instrument error models as the
/// salt client (`acid_assay`).
fn buyer_assay(
    data: &SaveData,
    component: &str,
    inventory: &[ChemicalAmount],
) -> Result<(InspectionValue, InspectionValue), EconomyError> {
    if component == "H2SO4" {
        return wet_lot_assay(
            data,
            inventory,
            "H2SO4",
            "NaCl",
            0x4832_534f_3400_0000,
            false,
            false,
        );
    }
    let definition = data
        .definitions
        .iter()
        .find(|d| d.component == component)
        .ok_or_else(|| EconomyError::UnknownPrice(component.into()))?;
    let mut client = ChallengeSession::new(
        definition.inspection_definition()?,
        data.seed.wrapping_add(data.state.day),
    )?;
    match client.submit(&vessel(inventory)) {
        Ok(report) => Ok((report.mass_kg, report.nacl_mass_fraction)),
        // SALT1c (SALT1b-4): saltworks salt retains adhering mother liquor unless
        // kiln-dried; city markets weigh the wet lot and assay its solid halite
        // fraction (paying only for halite, zero for moisture) while M6 orders
        // stay strictly dry.
        Err(chemifacta_challenge::ChallengeError::NotDrySolid) if component == "NaCl" => {
            wet_lot_assay(
                data,
                inventory,
                "NaCl",
                "NaCl",
                0x4e61_436c_7765_7400,
                true,
                true,
            )
        }
        Err(e) => Err(EconomyError::Inspection(e)),
    }
}

/// Shared buyer assay for non-dry regional lots (liquid sulfuric acid and wet
/// saltworks salt): sums non-gas species masses, extracts target mass, and
/// applies the salt inspection error models with a domain-separated seed.
fn wet_lot_assay(
    data: &SaveData,
    inventory: &[ChemicalAmount],
    target_formula: &str,
    inspection_component: &str,
    seed_salt: u64,
    require_solid_target: bool,
    reject_empty_target: bool,
) -> Result<(InspectionValue, InspectionValue), EconomyError> {
    let elements = chemifacta_core::element::ElementTable::builtin()
        .map_err(|e| EconomyError::Invalid(e.to_string()))?;
    let mut amounts: Vec<_> = inventory.iter().collect();
    amounts.sort_by(|a, b| a.formula.cmp(&b.formula).then(a.mol.total_cmp(&b.mol)));
    let target = config::parse_formula(target_formula)?;
    let (mut total, mut component_mass) = (0.0, 0.0);
    for amount in amounts {
        require(
            amount.mol.is_finite() && amount.mol >= 0.0 && amount.phase != Phase::Gas,
            "an assay lot cannot contain gas or negative moles",
        )?;
        if amount.mol == 0.0 {
            continue;
        }
        let formula = chemifacta_core::formula::Formula::parse(&amount.formula, &elements)
            .map_err(|e| EconomyError::Invalid(e.to_string()))?;
        let kg = amount.mol
            * formula
                .molar_mass(&elements)
                .map_err(|e| EconomyError::Invalid(e.to_string()))?
                .0;
        total += kg;
        if (!require_solid_target || amount.phase == Phase::Solid) && formula == target {
            component_mass += kg;
        }
    }
    require(total.is_finite() && total > 0.0, "empty assay lot")?;
    if reject_empty_target && component_mass <= 0.0 {
        return Err(EconomyError::Inspection(
            chemifacta_challenge::ChallengeError::NotDrySolid,
        ));
    }
    let inspection = data
        .definitions
        .iter()
        .find(|d| d.component == inspection_component)
        .ok_or_else(|| EconomyError::UnknownPrice(target_formula.into()))?
        .inspection_definition()?;
    let mut rng = data.seed.wrapping_add(data.state.day) ^ seed_salt;
    let mut measure = |truth: f64, model: chemifacta_challenge::ErrorModel| {
        rng = rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = rng;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
        let uniform = (x >> 11) as f64 / 9_007_199_254_740_992.0;
        let random = (2.0 * uniform - 1.0) * model.random_half_width;
        let value = ((truth + model.systematic_bias + random) / model.resolution).round()
            * model.resolution;
        InspectionValue {
            value,
            resolution: model.resolution,
            standard_uncertainty: model.standard_uncertainty(),
            maximum_error: model.maximum_error(),
        }
    };
    let mass = measure(total, inspection.inspection.mass_kg);
    let fraction = measure(
        component_mass / total,
        inspection.inspection.nacl_mass_fraction,
    );
    require(
        mass.value.is_finite() && fraction.value.is_finite(),
        "lot assay overflow",
    )?;
    Ok((mass, fraction))
}

fn quote(
    data: &SaveData,
    component: &str,
    inventory: &[ChemicalAmount],
) -> Result<MarketQuote, EconomyError> {
    let mut base_price_per_kg = data
        .config
        .market_prices
        .iter()
        .find(|p| p.component == component)
        .ok_or_else(|| EconomyError::UnknownPrice(component.into()))?
        .silver_per_kg;
    // ECON2b-1: sulfuric acid's reference price of the merchant markets.
    if let Some(p0) = chemical_market::base_price(data, 1, component) {
        base_price_per_kg = p0;
    }
    let (mass_kg, purity) = buyer_assay(data, component, inventory)?;
    let quality_coefficient = purity.value.clamp(0.0, 1.0);
    let quantity = mass_kg.value.max(0.0) * quality_coefficient;
    let demand_price_coefficient = market::price_coefficient(data, component, quantity)?;
    // Keep the original multiplication order for bit-exact legacy replay.
    let value =
        base_price_per_kg * mass_kg.value.max(0.0) * quality_coefficient * demand_price_coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    Ok(MarketQuote {
        component: component.into(),
        mass_kg,
        purity,
        quality_coefficient,
        base_price_per_kg,
        demand_price_coefficient,
        amount: value.floor() as u64,
        transport_days: data.config.market_transport_days,
    })
}

fn export_quote(
    data: &SaveData,
    component: &str,
    inventory: &[ChemicalAmount],
) -> Result<MarketQuote, EconomyError> {
    let view = export::view(data, component)?;
    let mut quote = quote(data, component, inventory)?;
    let quantity = quote.mass_kg.value.max(0.0) * quote.quality_coefficient;
    export::check_capacity(&view, quantity)?;
    // ECON1b: the mean price over the lot at the shared remote market.
    quote.base_price_per_kg =
        export::lot_price(data, &export::product(data, None, component)?, quantity)?;
    quote.demand_price_coefficient = 1.0;
    let value = quote.base_price_per_kg * quote.mass_kg.value.max(0.0) * quote.quality_coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid export valuation",
    )?;
    quote.amount = value.floor() as u64;
    Ok(quote)
}

/// `quote` at a W3 city market: the same buyer assay and BAL2 price curve,
/// with the city's own demand and supply pressure.
fn city_quote(
    data: &SaveData,
    region: u32,
    component: &str,
    inventory: &[ChemicalAmount],
) -> Result<MarketQuote, EconomyError> {
    let city = market::city(data, region)?;
    let base_price_per_kg = match chemical_market::base_price(data, region, component) {
        Some(p0) => p0,
        None => city.settings.base_price(data, component)?,
    };
    let (mass_kg, purity) = buyer_assay(data, component, inventory)?;
    let quality_coefficient = purity.value.clamp(0.0, 1.0);
    let quantity = mass_kg.value.max(0.0) * quality_coefficient;
    let demand_price_coefficient =
        market::city_price_coefficient(data, region, component, quantity)?;
    let value =
        base_price_per_kg * mass_kg.value.max(0.0) * quality_coefficient * demand_price_coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    Ok(MarketQuote {
        component: component.into(),
        mass_kg,
        purity,
        quality_coefficient,
        base_price_per_kg,
        demand_price_coefficient,
        amount: value.floor() as u64,
        transport_days: data.config.market_transport_days,
    })
}

/// CER1d: glass or quicklime by weight (no assay); glass also by its grade
/// coefficient (the pool's mass-weighted mean, captured settings).
fn ware_quote(
    data: &SaveData,
    ware: Ware,
    region: u32,
    kg: f64,
    grades: &BTreeMap<String, f64>,
) -> Result<MarketQuote, EconomyError> {
    // ELEC2d: bleaching powder is traded as powder of the reference
    // strength; the quality coefficient carries its own strength.
    let (market_kg, quality_coefficient) = match ware {
        Ware::Glass => (kg, ceramics_market::glass_grade_coefficient(data, grades)?),
        Ware::Porcelain => (
            kg,
            ceramics_market::porcelain_grade_coefficient(data, grades)?,
        ),
        Ware::Lime
        | Ware::Caustic
        | Ware::Glycerin
        | Ware::LampOil
        | Ware::ParaffinWax
        | Ware::Naphtha
        | Ware::Dye
        | Ware::RubberGoods
        | Ware::Ebonite
        | Ware::PhenolicResin
        | Ware::CaseinPlastic
        | Ware::Ethanol
        | Ware::AceticAcid
        | Ware::PressedYeast
        | Ware::SalicylicAcid
        | Ware::Aspirin
        | Ware::Acetanilide
        | Ware::Ether
        | Ware::Chloroform
        | Ware::RayonFiber
        | Ware::Cellophane
        | Ware::RefinedCopper
        | Ware::Bluestone
        | Ware::Lead
        | Ware::Litharge
        | Ware::Zinc
        | Ware::Tin
        | Ware::Bronze
        | Ware::Tinplate
        | Ware::Mercury
        | Ware::Vermilion
        | Ware::Accumulator
        | Ware::PhotoPaper
        | Ware::SiliconMetal
        | Ware::SiliconCarbide
        | Ware::Chlorosilane
        | Ware::UraniumYellow
        | Ware::ThoriumNitrate
        | Ware::RareEarthOxalate
        | Ware::RadiumChloride
        | Ware::Aluminium
        | Ware::EdibleGelatin
        | Ware::Starch => {
            require(grades.is_empty(), "this ware has no grades")?;
            (kg, 1.0)
        }
        Ware::BleachingPowder => ceramics_market::reference_strength_kg(data, kg, grades)?,
        // FERM2-3: sugar that does not meet the standard fetches the raw
        // sugar's share of the price (the ratio comes with the sale).
        // FERM3: glue by its jelly strength, preserved food by its meat.
        Ware::GranulatedSugar | Ware::AnimalGlue | Ware::PreservedFood => (
            kg,
            grades
                .get(ceramics_market::SUGAR_PRICE_RATIO)
                .copied()
                .unwrap_or(1.0)
                .clamp(0.0, 1.0),
        ),
    };
    let (base_price_per_kg, demand_price_coefficient) =
        ceramics_market::quote(data, ware, region, market_kg)?;
    let value = base_price_per_kg * kg * demand_price_coefficient * quality_coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    let exact = |value: f64| InspectionValue {
        value,
        resolution: 0.0,
        standard_uncertainty: 0.0,
        maximum_error: 0.0,
    };
    Ok(MarketQuote {
        component: ware.code().into(),
        mass_kg: exact(kg),
        purity: exact(1.0),
        quality_coefficient,
        base_price_per_kg,
        demand_price_coefficient,
        amount: value.floor() as u64,
        transport_days: 0,
    })
}

/// HP1e-2: pure HNO3 by weight (no assay) on the nitric acid market's
/// two-sided curve.
fn nitric_quote(
    data: &SaveData,
    region: u32,
    micrograms: u64,
) -> Result<MarketQuote, EconomyError> {
    require(micrograms > 0, "empty nitric acid sale")?;
    let kg = micrograms as f64 / 1e9;
    let (base_price_per_kg, demand_price_coefficient) =
        chemical_market::nitric_sale(data, region, kg)?.ok_or_else(|| {
            EconomyError::Invalid(format!("no nitric acid market in region {region}"))
        })?;
    let value = base_price_per_kg * kg * demand_price_coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    let exact = |value: f64| InspectionValue {
        value,
        resolution: 0.0,
        standard_uncertainty: 0.0,
        maximum_error: 0.0,
    };
    Ok(MarketQuote {
        component: chemical_market::NITRIC_COMPONENT.into(),
        mass_kg: exact(kg),
        purity: exact(1.0),
        quality_coefficient: 1.0,
        base_price_per_kg,
        demand_price_coefficient,
        amount: value.floor() as u64,
        transport_days: 0,
    })
}

/// MET1d-2: pig iron by weight (no assay: the lot's mass is what is sold).
/// HP1d: pure ammonia by weight (no assay) on ECON2's two-sided curve.
fn ammonia_quote(
    data: &SaveData,
    region: u32,
    micrograms: u64,
) -> Result<MarketQuote, EconomyError> {
    require(micrograms > 0, "empty ammonia sale")?;
    let kg = micrograms as f64 / 1e9;
    let missing = || EconomyError::Invalid(format!("no ammonia market in region {region}"));
    let base_price_per_kg = chemical_market::base_price(data, region, "NH3").ok_or_else(missing)?;
    let demand_price_coefficient =
        chemical_market::sale_coefficient(data, region, "NH3", kg)?.ok_or_else(missing)?;
    let value = base_price_per_kg * kg * demand_price_coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    let exact = |value: f64| InspectionValue {
        value,
        resolution: 0.0,
        standard_uncertainty: 0.0,
        maximum_error: 0.0,
    };
    Ok(MarketQuote {
        component: "NH3".into(),
        mass_kg: exact(kg),
        purity: exact(1.0),
        quality_coefficient: 1.0,
        base_price_per_kg,
        demand_price_coefficient,
        amount: value.floor() as u64,
        transport_days: 0,
    })
}

/// The copper share a command recorded without one is priced at (the share
/// the first price was set for).
fn default_cement_copper_fraction() -> f64 {
    0.75
}

fn cement_copper_quote(
    data: &SaveData,
    settings: &CopperSaleSettings,
    kg: f64,
    copper_fraction: f64,
) -> Result<MarketQuote, EconomyError> {
    let (base_price_per_kg, coefficient) =
        copper_market::quote(data, settings, kg, copper_fraction)?;
    let value = base_price_per_kg * kg * coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    let exact = |value: f64| InspectionValue {
        value,
        resolution: 0.0,
        standard_uncertainty: 0.0,
        maximum_error: 0.0,
    };
    Ok(MarketQuote {
        component: copper_market::COMPONENT.into(),
        mass_kg: exact(kg),
        purity: exact(1.0),
        quality_coefficient: 1.0,
        base_price_per_kg,
        demand_price_coefficient: coefficient,
        amount: value.floor() as u64,
        transport_days: 0,
    })
}

fn anode_slime_quote(
    data: &SaveData,
    settings: &SlimeSaleSettings,
    kg: f64,
    silver_kg: f64,
    gold_kg: f64,
) -> Result<MarketQuote, EconomyError> {
    let (base_price_per_kg, coefficient) =
        copper_trade::quote(data, settings, kg, silver_kg, gold_kg)?;
    let value = base_price_per_kg * kg * coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    let exact = |value: f64| InspectionValue {
        value,
        resolution: 0.0,
        standard_uncertainty: 0.0,
        maximum_error: 0.0,
    };
    Ok(MarketQuote {
        component: copper_trade::COMPONENT.into(),
        mass_kg: exact(kg),
        purity: exact(1.0),
        quality_coefficient: 1.0,
        base_price_per_kg,
        demand_price_coefficient: coefficient,
        amount: value.floor() as u64,
        transport_days: 0,
    })
}

fn blister_copper_quote(
    data: &SaveData,
    settings: &BlisterSaleSettings,
    kg: f64,
    copper_kg: f64,
    silver_kg: f64,
    gold_kg: f64,
) -> Result<MarketQuote, EconomyError> {
    let (base_price_per_kg, coefficient) =
        copper_trade::blister_quote(data, settings, kg, copper_kg, silver_kg, gold_kg)?;
    let value = base_price_per_kg * kg * coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    let exact = |value: f64| InspectionValue {
        value,
        resolution: 0.0,
        standard_uncertainty: 0.0,
        maximum_error: 0.0,
    };
    Ok(MarketQuote {
        component: copper_trade::BLISTER_COMPONENT.into(),
        mass_kg: exact(kg),
        purity: exact(1.0),
        quality_coefficient: 1.0,
        base_price_per_kg,
        demand_price_coefficient: coefficient,
        amount: value.floor() as u64,
        transport_days: 0,
    })
}

fn pig_iron_quote(data: &SaveData, region: u32, kg: f64) -> Result<MarketQuote, EconomyError> {
    let (base_price_per_kg, demand_price_coefficient) = iron_market::quote(data, region, kg)?;
    let value = base_price_per_kg * kg * demand_price_coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid market valuation",
    )?;
    let exact = |value: f64| InspectionValue {
        value,
        resolution: 0.0,
        standard_uncertainty: 0.0,
        maximum_error: 0.0,
    };
    Ok(MarketQuote {
        component: iron_market::COMPONENT.into(),
        mass_kg: exact(kg),
        purity: exact(1.0),
        quality_coefficient: 1.0,
        base_price_per_kg,
        demand_price_coefficient,
        amount: value.floor() as u64,
        transport_days: 0,
    })
}

/// `export_quote` at a W3 city merchant (its own price and monthly cap).
fn city_export_quote(
    data: &SaveData,
    region: u32,
    component: &str,
    inventory: &[ChemicalAmount],
) -> Result<MarketQuote, EconomyError> {
    let view = export::city_view(data, region, component)?;
    let mut quote = city_quote(data, region, component, inventory)?;
    let quantity = quote.mass_kg.value.max(0.0) * quote.quality_coefficient;
    export::check_capacity(&view, quantity)?;
    quote.base_price_per_kg = export::lot_price(
        data,
        &export::product(data, Some(region), component)?,
        quantity,
    )?;
    quote.demand_price_coefficient = 1.0;
    let value = quote.base_price_per_kg * quote.mass_kg.value.max(0.0) * quote.quality_coefficient;
    require(
        value.is_finite() && value >= 0.0 && value < MAX_MONEY as f64,
        "invalid export valuation",
    )?;
    quote.amount = value.floor() as u64;
    Ok(quote)
}

/// An operating price of the save's configuration; an item added after the
/// save was written (CH1b: the lead-chamber raw materials) takes the bundled
/// price. The amount is booked in the replay log, so replay never reads it.
/// ECON2b-1: the merchant chemical markets' prices come first once adopted.
fn operating_price(data: &SaveData, item: &str) -> Result<f64, EconomyError> {
    if let Some(price) = chemical_market::operating_price(data, item) {
        return Ok(price);
    }
    let config = &data.config;
    if let Some(p) = config.operating_prices.iter().find(|p| p.item == item) {
        return Ok(p.silver_per_kg);
    }
    EconomyConfig::bundled()?
        .operating_prices
        .iter()
        .find(|p| p.item == item)
        .map(|p| p.silver_per_kg)
        .ok_or_else(|| EconomyError::UnknownPrice(item.into()))
}

/// A reagent price of the save's configuration, else the bundled one (as
/// `operating_price`).
fn reagent_price(data: &SaveData, formula: &str) -> Result<f64, EconomyError> {
    let target = config::parse_formula(formula)?;
    if let Some(price) = chemical_market::reagent_price(data, &target)? {
        return Ok(price);
    }
    for c in [&data.config, &EconomyConfig::bundled()?] {
        for p in &c.reagent_prices {
            if config::parse_formula(&p.formula)? == target {
                return Ok(p.silver_per_mol);
            }
        }
    }
    Err(EconomyError::UnknownPrice(formula.into()))
}

fn rounded_cost(value: f64) -> Result<u64, EconomyError> {
    require(
        value.is_finite() && value > 0.0 && value.ceil() < MAX_MONEY as f64,
        "invalid cost",
    )?;
    Ok(value.ceil() as u64)
}

fn quantity_cost(quantity: f64, price: f64) -> Result<u64, EconomyError> {
    require(
        quantity.is_finite() && quantity > 0.0,
        "quantity must be positive and finite",
    )?;
    rounded_cost(quantity * price)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_that_differs_from_its_replay_fails_the_day_update_unchanged() {
        let mut e = Economy::new(1).unwrap();
        while e.day() < 30 {
            e.advance_day(1).unwrap();
        }
        // A state the log cannot produce (as a defect would leave it).
        e.data.state.orders[0].state = OrderState::Declined;
        let before = e.clone();
        assert!(e.advance_day(1).is_err());
        assert_eq!(e, before);
        assert!(e.data.base.is_none() && e.day() == 30);
        // Without the defect the same update takes the snapshot.
        e.data.state.orders[0].state = OrderState::Offered;
        e.advance_day(1).unwrap();
        assert_eq!(e.data.base.as_deref(), Some(&e.data.state));
        assert!(e.data.commands.is_empty() && e.day() == 31);
    }
}
