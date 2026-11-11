//! SX1 uses the same 48 physical cases x four credit choices as BAL2.
use super::*;

pub struct SalesPlan {
    pub local: Vessel,
    pub export: Option<Vessel>,
    pub local_kg: f64,
    pub export_kg: f64,
    pub outbound_cost: u64,
    pub regional_revenue: f64,
    pub export_revenue: f64,
    /// BAL6 P9: the merchant the plan sold to (None: the bundled founding
    /// merchant, which does not buy since BAL6).
    pub merchant: Option<ExportSettings>,
}

impl SalesPlan {
    pub fn total_revenue(&self) -> f64 {
        self.regional_revenue + self.export_revenue
    }
    pub fn total_cost(&self, case: &Case) -> u64 {
        case.expenses.total() - case.expenses.outbound_transport + self.outbound_cost
    }
    pub fn net(&self, case: &Case) -> f64 {
        self.total_revenue() - self.total_cost(case) as f64
    }
    pub fn payback_years(&self, case: &Case) -> Option<f64> {
        (self.net(case) > 0.0)
            .then(|| case.quote.construction_silver as f64 / (365.0 * self.net(case)))
    }
    pub fn dispatch(&self, economy: &mut Economy, days: u64) -> Result<()> {
        economy.sell_to_market_with_transport_days("Na2CO3", &self.local, days)?;
        if let Some(lot) = &self.export {
            economy.sell_to_export_with_transport_days("Na2CO3", lot, days)?;
        }
        Ok(())
    }
}

pub fn plan(case: &Case, region: &Region, map: &PublicScenario) -> Result<SalesPlan> {
    plan_with(case, region, map, None)
}

/// `plan` with an explicit merchant (BAL6 P9: e.g. a port city's). A
/// merchant whose price is zero or below buys nothing: the whole day goes to
/// the regional market (BAL5 "売り方 B").
pub fn plan_with(
    case: &Case,
    region: &Region,
    map: &PublicScenario,
    merchant: Option<ExportSettings>,
) -> Result<SalesPlan> {
    let mut account = Economy::new(SEED)?;
    account.set_market_population(case.population)?;
    if let Some(settings) = &merchant {
        account.set_export_settings(settings.clone())?;
    }
    let demand = account
        .market_view()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .ok_or("demand")?
        .demand_kg_per_day;
    let buys = account
        .export_view()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .ok_or("export product")?
        .export_price_per_kg
        > 0.0;
    let q = case.quote.product_kg_per_day;
    let local_kg = if buys { q.min(demand) } else { q };
    let export_kg = (q - local_kg).max(0.0);
    let cap = account
        .export_view()
        .into_iter()
        .find(|v| v.component == "Na2CO3")
        .ok_or("export product")?
        .monthly_cap_kg;
    // No unlimited merchant assumption: refuse a projection whose daily plan
    // could not be contracted for every day of an accounting month.
    let month_days = EconomyConfig::bundled()?.days_per_month;
    if export_kg * month_days as f64 > cap {
        return Err("daily export plan exceeds monthly capacity".into());
    }
    let local = scaled_vessel(&case.product, local_kg / q);
    let export = (export_kg > 0.0).then(|| scaled_vessel(&case.product, export_kg / q));
    let city = region.truth().cities()[0].position;
    let to = map
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .ok_or("city")?
        .id;
    let mut outbound_cost = 0;
    for amount in [local_kg, export_kg].into_iter().filter(|v| *v > 0.0) {
        let freight = map.network.route(
            &map.catalog,
            &FreightRequest {
                from: case.quote.candidate,
                to,
                cargo: "soda_ash".into(),
                amount: Grams((amount * 1000.0).ceil() as u64),
                metric: RouteMetric::Cost,
            },
        )?;
        outbound_cost += freight.cost_microcredits.div_ceil(1_000_000);
        assert_eq!(
            case.transport_days,
            freight.duration_seconds.div_ceil(86400).max(1)
        );
    }
    // Warm regional pressure with the preceding day's identical local lot,
    // as in BAL2. Export stays outside regional supply. Then run a whole month
    // through public quotes/contracts, checking actual measured cap usage.
    for _ in 0..month_days {
        account.sell_to_market_with_transport_days("Na2CO3", &local, 0)?;
        account.advance_day(0)?;
    }
    let mut regional_revenue = 0_u64;
    let mut export_revenue = 0_u64;
    for _ in 0..month_days {
        regional_revenue += account
            .sell_to_market_with_transport_days("Na2CO3", &local, 0)?
            .quote
            .amount;
        if let Some(lot) = &export {
            export_revenue += account
                .sell_to_export_with_transport_days("Na2CO3", lot, 0)?
                .quote
                .amount;
        }
        account.advance_day(0)?;
    }
    Ok(SalesPlan {
        local,
        export,
        local_kg,
        export_kg,
        outbound_cost,
        regional_revenue: regional_revenue as f64 / month_days as f64,
        export_revenue: export_revenue as f64 / month_days as f64,
        merchant,
    })
}
