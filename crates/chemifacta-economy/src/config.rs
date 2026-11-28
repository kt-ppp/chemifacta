use std::collections::BTreeSet;

use chemifacta_challenge::{AssayModel, ChallengeDefinition, RewardSchedule};
use chemifacta_core::{element::ElementTable, formula::Formula};
use serde::{Deserialize, Serialize};

use crate::{EconomyError, MAX_MONEY, require};

pub const SALT_ORDER_ID: &str = "salt";
pub const SODA_ORDER_ID: &str = "soda_ash";
/// Components a market may trade (CH1b: sulfuric acid, priced per kg of
/// H2SO4 by the buyer's acid assay).
pub const MARKET_COMPONENTS: [&str; 3] = ["NaCl", "Na2CO3", "H2SO4"];
/// Components a special order may ask for (dry-solid inspections).
pub const ORDER_COMPONENTS: [&str; 2] = ["NaCl", "Na2CO3"];

/// Provisional game settings. These prices are not real chemical data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EconomyConfig {
    pub schema_version: u32,
    pub provisional_note: String,
    pub starting_funds: u64,
    pub lab_sample_count: u32,
    pub labor_per_equipment_day: u64,
    pub survey_fee: u64,
    pub days_per_month: u64,
    pub market_transport_days: u64,
    /// Current-revision custom configurations may omit demand pricing. Archives
    /// from the pre-BAL2 monetary revision are rejected by the schema check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market: Option<crate::MarketSettings>,
    pub market_prices: Vec<MarketPrice>,
    pub operating_prices: Vec<OperatingPrice>,
    pub reagent_prices: Vec<ReagentPrice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketPrice {
    pub component: String,
    pub silver_per_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperatingPrice {
    pub item: String,
    pub silver_per_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReagentPrice {
    pub formula: String,
    pub silver_per_mol: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderDefinition {
    pub id: String,
    pub client: String,
    pub title: String,
    pub request: String,
    pub component: String,
    pub minimum_mass_fraction: f64,
    pub minimum_mass_kg: f64,
    pub quality_condition: String,
    pub quantity_condition: String,
    pub deadline_days: u64,
    pub reward: u64,
    /// Planet region whose city placed the order and where it is delivered
    /// (W3). Absent for the founding region, so older archives keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<u32>,
}

impl EconomyConfig {
    pub fn bundled() -> Result<Self, EconomyError> {
        static BUNDLED: std::sync::OnceLock<EconomyConfig> = std::sync::OnceLock::new();
        if let Some(config) = BUNDLED.get() {
            return Ok(config.clone());
        }
        let mut config = Self::from_toml(include_str!("../../../data/economy/config.toml"))?;
        if let Some(m) = &mut config.market {
            m.fertilizer = Some(crate::fertilizer_market::FertilizerMarketSettings::bundled()?);
        }
        config.validate()?;
        let _ = BUNDLED.set(config.clone());
        Ok(config)
    }

    pub fn from_toml(text: &str) -> Result<Self, EconomyError> {
        let config: Self = toml::from_str(text)?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), EconomyError> {
        require(
            (1..=10).contains(&self.lab_sample_count),
            "invalid initial laboratory sample count",
        )?;
        require(
            self.schema_version == 2,
            "unsupported economy config schema",
        )?;
        require(
            !self.provisional_note.trim().is_empty(),
            "missing provisional note",
        )?;
        require(
            [
                self.starting_funds,
                self.labor_per_equipment_day,
                self.survey_fee,
            ]
            .into_iter()
            .all(|v| v <= MAX_MONEY)
                && self.days_per_month > 0
                && self.survey_fee > 0,
            "invalid monetary or calendar setting",
        )?;
        let mut components = BTreeSet::new();
        for price in &self.market_prices {
            require(
                MARKET_COMPONENTS.contains(&price.component.as_str())
                    && components.insert(&price.component)
                    && positive(price.silver_per_kg),
                "invalid or duplicate market price; only configured client assays are supported",
            )?;
        }
        require(
            ORDER_COMPONENTS
                .iter()
                .all(|c| components.contains(&c.to_string())),
            "both initial market products require prices",
        )?;
        if let Some(market) = &self.market {
            market.validate()?;
            require(
                market
                    .products
                    .iter()
                    .all(|p| components.contains(&p.component)),
                "every market product requires a price",
            )?;
        }
        let mut items = BTreeSet::new();
        for price in &self.operating_prices {
            require(
                !price.item.trim().is_empty()
                    && items.insert(&price.item)
                    && positive(price.silver_per_kg),
                "invalid or duplicate operating price",
            )?;
        }
        let mut formulas = BTreeSet::new();
        for price in &self.reagent_prices {
            require(
                formulas.insert(parse_formula(&price.formula)?) && positive(price.silver_per_mol),
                "invalid or duplicate reagent price",
            )?;
        }
        Ok(())
    }
}

impl OrderDefinition {
    pub fn bundled() -> Result<Vec<Self>, EconomyError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Orders {
            orders: Vec<OrderDefinition>,
        }
        let data: Orders = toml::from_str(include_str!("../../../data/economy/orders.toml"))?;
        validate_orders(&data.orders)?;
        Ok(data.orders)
    }

    pub fn validate(&self) -> Result<(), EconomyError> {
        for text in [
            &self.id,
            &self.client,
            &self.title,
            &self.request,
            &self.quality_condition,
            &self.quantity_condition,
        ] {
            require(!text.trim().is_empty(), "empty order text")?;
        }
        require(
            self.region.is_none_or(|n| n >= 2),
            "order region must be omitted for the founding region",
        )?;
        require(
            matches!(self.component.as_str(), "NaCl" | "Na2CO3")
                && self.deadline_days > 0
                && self.reward > 0
                && self.reward <= MAX_MONEY,
            "invalid order component, deadline or reward",
        )?;
        self.inspection_definition()?.validate()?;
        Ok(())
    }

    /// Reuses M6 unchanged. DirectSolid for Na2CO3 is an explicitly simplified
    /// identified-solid assay, not the NaCl impurity conversion convention.
    pub(crate) fn inspection_definition(&self) -> Result<ChallengeDefinition, EconomyError> {
        let mut d = ChallengeDefinition::builtin_salt_lake()?;
        d.id.clone_from(&self.id);
        d.title.clone_from(&self.title);
        d.client.clone_from(&self.client);
        d.request.clone_from(&self.request);
        d.provisional_note = crate::saved::ORDER_INSPECTION_NOTE.into();
        d.conditions.minimum_mass_kg = self.minimum_mass_kg;
        d.conditions.minimum_nacl_mass_fraction = self.minimum_mass_fraction;
        d.inspection.component_formula.clone_from(&self.component);
        if self.component == "Na2CO3" {
            d.inspection.assay = AssayModel::DirectSolid;
        }
        // The economy owns the sole monetary reward, not the assay session.
        d.rewards = RewardSchedule {
            accepted: 0,
            candidate: 0,
            verified: 0,
            reproducible: 0,
        };
        Ok(d)
    }
}

pub(crate) fn validate_orders(orders: &[OrderDefinition]) -> Result<(), EconomyError> {
    let mut ids = BTreeSet::new();
    for order in orders {
        order.validate()?;
        require(ids.insert(&order.id), "duplicate order ID")?;
    }
    Ok(())
}

pub(crate) fn parse_formula(text: &str) -> Result<Formula, EconomyError> {
    let elements = ElementTable::builtin().map_err(|e| EconomyError::Invalid(e.to_string()))?;
    let formula =
        Formula::parse(text, &elements).map_err(|e| EconomyError::Invalid(e.to_string()))?;
    formula
        .molar_mass(&elements)
        .map_err(|e| EconomyError::Invalid(e.to_string()))?;
    Ok(formula)
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}
