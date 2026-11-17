//! BAL2 acceptance calculations use actual regional capacity, crew and calibrated prices.
//! Cash forecasts hold source composition and daily operation constant; negative
//! cash is an external financing requirement, not a playable negative balance.
use chemifacta_economy::{
    Economy, EconomyConfig, ExportSettings, LedgerCategory, OrderDefinition,
    regional::{FactoryQuote, FactorySize, Feed, RegionalIndustry},
};
use chemifacta_environment::{Phase, Stock};
use chemifacta_industry::{
    Costs, Material, Origin, ProcessPlan, public::PublicScenario,
    scenario::fully_surveyed_knowledge,
};
use chemifacta_lab::{ChemicalAmount, Vessel, VesselSpec};
use chemifacta_logistics::{FreightRequest, Grams, NodeId, RouteMetric};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
use chemifacta_world::{Position, Region};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub const SEED: u64 = 8141;
pub const DAYS: usize = 730;
#[path = "bal1/proposal.rs"]
pub mod proposal;
#[path = "bal1/sx1.rs"]
pub mod sx1;
type Fixture = (
    Region,
    RegionalIndustry,
    PublicScenario,
    Vec<(String, NodeId)>,
);

#[derive(Debug, Clone, Default)]
pub struct Expenses {
    pub raw: u64,
    pub fuel: u64,
    pub ammonia: u64,
    pub heat: u64,
    pub process_disposal: u64,
    pub upstream_disposal: u64,
    pub inbound_transport: u64,
    pub outbound_transport: u64,
    pub labor: u64,
}
impl Expenses {
    pub fn total(&self) -> u64 {
        self.raw
            + self.fuel
            + self.ammonia
            + self.heat
            + self.process_disposal
            + self.upstream_disposal
            + self.inbound_transport
            + self.outbound_transport
            + self.labor
    }
}

pub struct Case {
    pub site: String,
    pub position: Position,
    pub route: SodaRoute,
    pub recovery: f64,
    pub population: u64,
    pub quote: FactoryQuote,
    pub expenses: Expenses,
    pub revenue: u64,
    pub net: i64,
    pub product: Vessel,
    pub transport_days: u64,
    pub first_production_day: u64,
    pub model_kg_day: f64,
}
impl Case {
    pub fn payback_years(&self) -> Option<f64> {
        (self.net > 0).then(|| self.quote.construction_silver as f64 / (365.0 * self.net as f64))
    }
    pub fn method(&self) -> &'static str {
        match self.route {
            SodaRoute::Leblanc => "sulfate",
            SodaRoute::Solvay => "ammonia",
        }
    }
}

fn ceil(value: f64) -> u64 {
    value.ceil() as u64
}
fn kg(stock: &Stock) -> Result<f64> {
    Ok(stock.total()?.0 as f64 / 1e9)
}

fn purchase(feed: &Feed, c: &Costs) -> Result<u64> {
    let value = match feed.material {
        Material::Brine => feed
            .daily_stock
            .entries()
            .iter()
            .map(|(s, m)| {
                m.0 as f64 / 1e9
                    * if s.formula() == "H2O" {
                        c.water_per_kg
                    } else {
                        c.brine_salt_per_kg
                    }
            })
            .sum(),
        // SALT1b-2: the city merchant's salt is paid by its whole lot.
        material => {
            kg(feed.merchant_lot.as_ref().unwrap_or(&feed.daily_stock))?
                * match material {
                    Material::Salt => feed.silver_per_kg.unwrap_or(c.salt_per_kg),
                    Material::Limestone => c.limestone_per_kg,
                    Material::ReducingCarbon | Material::FuelCarbon => c.carbon_per_kg,
                    Material::Water => c.water_per_kg,
                    Material::SulfuricAcid => c.sulfuric_acid_per_kg,
                    Material::Sulfur => c.sulfur_per_kg,
                    Material::Ammonia => c.ammonia_per_kg,
                    Material::CarbonDioxide => c.co2_per_kg,
                    _ => return Err("unexpected incoming material".into()),
                }
        }
    };
    Ok(ceil(value))
}

fn vessel(stock: &Stock) -> Result<Vessel> {
    let table = chemifacta_core::element::ElementTable::builtin()?;
    let mut result = Vessel::empty(VesselSpec::beaker(1e6));
    for (chemical, mass) in stock.entries() {
        let formula = chemifacta_core::formula::Formula::parse(chemical.formula(), &table)?;
        result.inventory.push(ChemicalAmount {
            formula: chemical.formula().into(),
            phase: match chemical.phase() {
                Phase::Solid => chemifacta_lab::Phase::Solid,
                Phase::Liquid => chemifacta_lab::Phase::Liquid,
                Phase::Gas => chemifacta_lab::Phase::Gas,
                Phase::Aqueous => chemifacta_lab::Phase::Aqueous,
            },
            mol: mass.0 as f64 / 1e9 / formula.molar_mass(&table)?.0,
        });
    }
    Ok(result)
}

pub fn scaled_vessel(v: &Vessel, factor: f64) -> Vessel {
    let mut v = v.clone();
    for amount in &mut v.inventory {
        amount.mol *= factor;
    }
    v
}

pub fn continuous_sales(product: &Vessel, population: u64, factories: u64) -> Result<u64> {
    let lot = scaled_vessel(product, factories as f64);
    let mut market = Economy::new(SEED)?;
    market.set_market_population(population)?;
    market.sell_to_market_with_transport_days("Na2CO3", &lot, 0)?;
    market.advance_day(0)?;
    Ok(market.market_quote("Na2CO3", &lot)?.amount)
}

/// Actual M14 operation with warehouse accumulation, no market sales/rewards.
pub fn actual_trace(
    case: &Case,
    region: &Region,
    runtime: &RegionalIndustry,
) -> Result<Vec<(u64, bool, i64, u64)>> {
    let mut region = region.clone();
    let mut runtime = runtime.clone();
    let mut economy = Economy::new(SEED)?;
    economy.borrow("medium")?;
    runtime.build_scaled(
        &mut region,
        case.quote.candidate,
        case.route,
        case.quote.settings.clone(),
        case.quote.size,
        case.quote.capacity_factor,
        &mut economy,
    )?;
    let mut trace = Vec::new();
    for day in 1..=30 {
        let report = runtime.advance_day(&mut region, &mut economy)?;
        let view = economy.player_view();
        trace.push((day, !report.produced.is_empty(), view.today_net, view.funds));
    }
    assert!(runtime.conservation_audit(&region)?.balanced);
    Ok(trace)
}

fn distance(a: Position, b: Position) -> u64 {
    u64::from(a.x_m.abs_diff(b.x_m)).pow(2) + u64::from(a.z_m.abs_diff(b.z_m)).pow(2)
}

/// Fully surveyed TEST fixture, never installed into the player game.
pub fn fixture(seed: u64) -> Result<Fixture> {
    let mut region = Region::generate(seed)?;
    for report in fully_surveyed_knowledge(&region)?.reports() {
        region.apply_survey(report.clone())?;
    }
    let runtime = RegionalIndustry::new(&mut region)?;
    let map = PublicScenario::build(&region, region.knowledge())?;
    let city = region.truth().cities()[0].position;
    let lake = region
        .truth()
        .terrain()
        .position(region.truth().lakes()[0].minimum)
        .ok_or("lake")?;
    let coal = map
        .terminals
        .iter()
        .find(|t| t.material == Material::FuelCarbon)
        .ok_or("coal")?;
    let coal = map.network.nodes()[&coal.node].position;
    let nearest = |position| {
        *map.candidates
            .iter()
            .min_by_key(|id| (distance(map.network.nodes()[id].position, position), **id))
            .unwrap()
    };
    let sites = vec![
        ("city".into(), nearest(city)),
        ("shore".into(), nearest(lake)),
        ("coal-side".into(), nearest(coal)),
    ];
    Ok((region, runtime, map, sites))
}

pub fn measure(
    region: &Region,
    runtime: &RegionalIndustry,
    map: &PublicScenario,
    site: &str,
    candidate: NodeId,
    route: SodaRoute,
    recovery: f64,
) -> Result<Case> {
    measure_scaled(region, runtime, map, site, candidate, route, recovery, 1.0)
}

#[allow(clippy::too_many_arguments)]
pub fn measure_scaled(
    region: &Region,
    runtime: &RegionalIndustry,
    map: &PublicScenario,
    site: &str,
    candidate: NodeId,
    route: SodaRoute,
    recovery: f64,
    factor: f64,
) -> Result<Case> {
    let settings = SodaSettings {
        ammonia_recovery: recovery,
        ..SodaSettings::default()
    };
    measure_settings(
        region, runtime, map, site, candidate, route, settings, factor,
    )
}

/// R1 reuses the SX1 accounting and physical operation with explicit settings.
/// The legacy wrapper above deliberately retains its original numerical path.
#[allow(clippy::too_many_arguments)]
pub fn measure_settings(
    region: &Region,
    runtime: &RegionalIndustry,
    map: &PublicScenario,
    site: &str,
    candidate: NodeId,
    route: SodaRoute,
    settings: SodaSettings,
    factor: f64,
) -> Result<Case> {
    measure_settings_inner(
        region, runtime, map, site, candidate, route, settings, factor, true,
    )
}

/// R2 search shortcut: identical quotes and upstream-purification formula;
/// only the selected candidates are checked by an actual procurement day.
#[allow(dead_code, clippy::too_many_arguments)]
pub fn measure_settings_estimate(
    region: &Region,
    runtime: &RegionalIndustry,
    map: &PublicScenario,
    site: &str,
    candidate: NodeId,
    route: SodaRoute,
    settings: SodaSettings,
    factor: f64,
) -> Result<Case> {
    measure_settings_inner(
        region, runtime, map, site, candidate, route, settings, factor, false,
    )
}

#[allow(clippy::too_many_arguments)]
fn measure_settings_inner(
    region: &Region,
    runtime: &RegionalIndustry,
    map: &PublicScenario,
    site: &str,
    candidate: NodeId,
    route: SodaRoute,
    settings: SodaSettings,
    factor: f64,
    check_actual: bool,
) -> Result<Case> {
    let quote = runtime.quote_build_scaled(
        region,
        candidate,
        route,
        settings.clone(),
        FactorySize::Pilot,
        factor,
    )?;
    let costs = Costs::bundled()?;
    let plan = ProcessPlan::solve(&ProcessModel::soda()?, route, quote.settings.clone())?;
    let recovery = plan
        .metrics
        .ammonia_recovery_fraction
        .unwrap_or(plan.settings.ammonia_recovery);
    let mut expenses = Expenses {
        labor: Economy::new(SEED)?.labor_quote(quote.crew_count)?,
        heat: ceil(
            plan.metrics.external_heating_gj_per_t * quote.product_kg_per_day / 1000.0
                * costs.external_heat_per_gj,
        ),
        ..Expenses::default()
    };
    for feed in &quote.feeds {
        let cost = purchase(feed, &costs)?;
        match feed.material {
            Material::FuelCarbon => expenses.fuel += cost,
            Material::Ammonia => expenses.ammonia += cost,
            _ => expenses.raw += cost,
        }
        expenses.inbound_transport += feed.route.cost_microcredits.div_ceil(1_000_000);
    }
    let mut disposal = 0.0;
    for (port, stock) in &quote.outputs {
        disposal += kg(stock)?
            * match port.as_str() {
                "cas-residue" | "crystallizer-residue" => costs.solid_waste_per_kg,
                "cacl2-effluent" | "calciner-water" | "purification-sludge" => {
                    costs.liquid_waste_per_kg
                }
                "hcl-emission" => costs.hcl_emission_per_kg,
                _ => 0.0,
            };
    }
    expenses.process_disposal = ceil(disposal);
    // Cross-check private regional price/rounding logic against its public quote.
    assert_eq!(expenses.total(), quote.operating_silver_per_day);
    // First actual day procures one lot of each port, with no ready input stock.
    // Its Disposal ledger measures upstream purification omitted from the quote.
    if check_actual {
        let mut r = region.clone();
        let mut sim = runtime.clone();
        let mut account = if plan.settings.ammonia_recovery_conditions.is_some() {
            // R1's many-stage demonstration can exceed the available loan. This
            // treasury is only for verifying one real procurement day; the cash
            // forecast below still uses the player's actual funds and loan limits.
            let mut config = EconomyConfig::bundled()?;
            config.starting_funds = 100_000_000;
            Economy::with_config(SEED, config, OrderDefinition::bundled()?)?
        } else {
            Economy::new(SEED)?
        };
        account.borrow("medium")?;
        sim.build_scaled(
            &mut r,
            candidate,
            route,
            quote.settings.clone(),
            quote.size,
            quote.capacity_factor,
            &mut account,
        )?;
        let day = sim.advance_day(&mut r, &mut account)?;
        assert!(day.produced.is_empty());
        assert!(sim.conservation_audit(&r)?.balanced);
        for entry in account
            .player_view()
            .ledger
            .iter()
            .filter(|e| e.day == account.player_view().day)
        {
            if entry.category == LedgerCategory::Disposal {
                expenses.upstream_disposal += entry.amount.unsigned_abs();
            }
        }
        let booked_raw: u64 = account
            .player_view()
            .ledger
            .iter()
            .filter(|e| {
                e.day == account.player_view().day
                    && e.category == LedgerCategory::FuelAndRawMaterial
            })
            .map(|e| e.amount.unsigned_abs())
            .sum();
        let startup_lots = 1 + u64::from(quote.settings.brine_purification.is_some());
        assert_eq!(
            booked_raw,
            startup_lots * (expenses.raw + expenses.fuel + expenses.ammonia)
        );
        // The case is a steady daily engineering comparison; reserve stock is
        // bought separately at startup in the actual World/play scenarios.
        expenses.upstream_disposal /= startup_lots;
    }
    let predicted_upstream: u64 = quote
        .feeds
        .iter()
        .map(|f| proposal::upstream_disposal(f, region, runtime, &costs))
        .collect::<Result<Vec<_>>>()?
        .iter()
        .sum();
    if check_actual {
        assert_eq!(predicted_upstream, expenses.upstream_disposal);
    } else {
        expenses.upstream_disposal = predicted_upstream;
    }
    let product = vessel(&quote.outputs["product"])?;
    let city = &region.truth().cities()[0];
    let to = map
        .network
        .nodes()
        .values()
        .find(|n| n.position == city.position)
        .ok_or("city")?
        .id;
    let freight = map.network.route(
        &map.catalog,
        &FreightRequest {
            from: candidate,
            to,
            cargo: "soda_ash".into(),
            amount: Grams(u64::try_from(
                quote.outputs["product"].total()?.0.div_ceil(1_000_000),
            )?),
            metric: RouteMetric::Cost,
        },
    )?;
    expenses.outbound_transport = freight.cost_microcredits.div_ceil(1_000_000);
    let mut market = Economy::new(SEED)?;
    market.set_market_population(city.population)?;
    market.sell_to_market_with_transport_days("Na2CO3", &product, 0)?;
    market.advance_day(0)?;
    let revenue = market.market_quote("Na2CO3", &product)?.amount;
    let input_wait = quote
        .feeds
        .iter()
        .map(|f| f.route.duration_seconds.div_ceil(86400).max(1))
        .max()
        .unwrap_or(1);
    Ok(Case {
        site: site.into(),
        position: quote.position,
        route,
        recovery,
        population: city.population,
        net: revenue as i64 - expenses.total() as i64,
        quote,
        expenses,
        revenue,
        product,
        transport_days: freight.duration_seconds.div_ceil(86400).max(1),
        first_production_day: input_wait + 1,
        model_kg_day: plan.metrics.product_kg_s * 86400.0,
    })
}

pub struct CashForecast {
    pub borrowed_principal: u64,
    pub remaining_principal: u64,
    pub checkpoints: Vec<(u64, i64)>,
    pub first_shortfall: Option<u64>,
    pub principal: u64,
    pub interest: u64,
    pub order_day: u64,
    pub order_reward: u64,
    pub minimum: i64,
    pub end: i64,
}

/// Optimistic two-year financing forecast: first salt reward already earned;
/// survey/lab/startup costs excluded. One lot is purchased/processed each day
/// once the first input deliveries arrive. It stops representing playable cash
/// at the first shortfall; the signed continuation quantifies funding required.
pub fn forecast(case: &Case) -> Result<CashForecast> {
    forecast_with_loan(case, "medium")
}

pub fn forecast_with_loan(case: &Case, loan_kind: &str) -> Result<CashForecast> {
    forecast_with_sales(case, loan_kind, None)
}

pub fn forecast_with_exports(
    case: &Case,
    loan_kind: &str,
    sales: &sx1::SalesPlan,
) -> Result<CashForecast> {
    forecast_with_sales(case, loan_kind, Some(sales))
}

/// T1 (BAL4): the same forecast with the OPS1 upkeep (silver per day, paid
/// every day from the first day) taken from the balance.
#[allow(dead_code)]
pub fn forecast_with_exports_and_upkeep(
    case: &Case,
    loan_kind: &str,
    sales: &sx1::SalesPlan,
    upkeep_per_day: u64,
) -> Result<CashForecast> {
    forecast_with_sales_and_upkeep(case, loan_kind, Some(sales), upkeep_per_day)
}

fn forecast_with_sales(
    case: &Case,
    loan_kind: &str,
    exports: Option<&sx1::SalesPlan>,
) -> Result<CashForecast> {
    forecast_with_sales_and_upkeep(case, loan_kind, exports, 0)
}

fn forecast_with_sales_and_upkeep(
    case: &Case,
    loan_kind: &str,
    exports: Option<&sx1::SalesPlan>,
    upkeep_per_day: u64,
) -> Result<CashForecast> {
    let config = EconomyConfig::bundled()?;
    let definitions = OrderDefinition::bundled()?;
    let salt_reward = definitions
        .iter()
        .find(|d| d.id == "salt")
        .ok_or("salt")?
        .reward;
    let loan = Economy::new(SEED)?
        .loan_quotes()
        .into_iter()
        .find(|q| q.kind == loan_kind)
        .ok_or("loan kind")?;
    let mut balance = (config.starting_funds + salt_reward + loan.principal) as i64
        - case.quote.construction_silver as i64;
    // The large test-only treasury lets public market/loan APIs quote all 730
    // days even after the separate player-budget projection has become negative.
    let mut funded = config;
    funded.starting_funds = 100_000_000;
    let mut economy = Economy::with_config(SEED, funded, definitions)?;
    economy.set_market_population(case.population)?;
    if let Some(settings) = exports.and_then(|p| p.merchant.clone()) {
        economy.set_export_settings(settings)?;
    }
    economy.borrow(loan_kind)?;
    economy.accept_order("soda_ash")?;
    let mut forecast = CashForecast {
        borrowed_principal: loan.principal,
        remaining_principal: loan.principal,
        checkpoints: vec![(0, balance)],
        first_shortfall: (balance < 0).then_some(0),
        principal: 0,
        interest: 0,
        order_day: 0,
        order_reward: 0,
        minimum: balance,
        end: balance,
    };
    let mut order_lots = 0;
    // Avoid the client measurement uncertainty at precisely 200 kg.
    let required_lots = ((201.0 / case.quote.product_kg_per_day).ceil() as u64).max(1);
    for elapsed in 1..=DAYS as u64 {
        let before = economy.player_view().funds;
        let day = economy.advance_day(0)?;
        balance += economy.player_view().funds as i64 - before as i64;
        balance -= upkeep_per_day as i64;
        for payment in day.loan_payments {
            assert!(payment.paid);
            forecast.principal += payment.principal;
            forecast.interest += payment.interest;
        }
        if elapsed == 1 {
            // Purchase the first input lot (source purification included).
            balance -= (case.expenses.raw
                + case.expenses.fuel
                + case.expenses.ammonia
                + case.expenses.inbound_transport
                + case.expenses.upstream_disposal) as i64;
        }
        if elapsed >= case.first_production_day {
            let outbound = exports.map_or(case.expenses.outbound_transport, |p| p.outbound_cost);
            balance -= (case.expenses.total() - case.expenses.outbound_transport + outbound) as i64;
            if forecast.order_day == 0 {
                // No product freight while accumulating for the on-site client
                // submission, matching the current M14 delivery boundary.
                balance += outbound as i64;
                order_lots += 1;
                if order_lots == required_lots {
                    let report = economy.submit_order(
                        "soda_ash",
                        &scaled_vessel(&case.product, required_lots as f64),
                    )?;
                    assert!(report.inspection.passed);
                    balance += report.credited_funds as i64;
                    forecast.order_day = elapsed;
                    forecast.order_reward = report.credited_funds;
                }
            } else {
                if let Some(sales) = exports {
                    sales.dispatch(&mut economy, case.transport_days)?;
                } else {
                    let report = economy.sell_to_market_with_transport_days(
                        "Na2CO3",
                        &case.product,
                        case.transport_days,
                    )?;
                    assert_eq!(report.credited_funds, 0);
                }
            }
        }
        if balance < 0 && forecast.first_shortfall.is_none() {
            forecast.first_shortfall = Some(elapsed);
        }
        forecast.minimum = forecast.minimum.min(balance);
        if [30, 90, 180, 365, 730].contains(&elapsed) {
            forecast.checkpoints.push((elapsed, balance));
        }
    }
    forecast.end = balance;
    forecast.remaining_principal = forecast.borrowed_principal - forecast.principal;
    Ok(forecast)
}
