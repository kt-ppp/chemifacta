//! Independent engineering sensitivity requested by the coordinator.
//! No apparatus rating or new physical law is asserted by this calculation.
use super::*;

/// Use M14's source inventories, whole-litre withdrawals and integer-gram
/// ore extraction, holding initial composition fixed. Cross-checked against
/// actual first-day M14 procurement ledger for every baseline case.
pub fn upstream_disposal(
    feed: &Feed,
    region: &Region,
    runtime: &RegionalIndustry,
    costs: &Costs,
) -> Result<u64> {
    if feed.port == "raw-brine-intake:feed" {
        let source = &runtime.environment().water_nodes()
            [&runtime.environment().lake_node().ok_or("lake")?]
            .stock;
        let model = ProcessModel::soda()?;
        let mut sodium = 0.0;
        for (c, m) in source.entries() {
            let sp = model.species(c.formula(), chemifacta_core::species::Phase::Aqueous)?;
            let na = f64::from(*sp.formula().composition().get("Na").unwrap_or(&0));
            sodium += m.0 as f64 * na * model.molar_mass("Na")? / model.molar_mass(c.formula())?;
        }
        let need = feed
            .daily_stock
            .mass(&chemifacta_environment::Chemical::new(
                "Na+",
                Phase::Aqueous,
            )?)
            .0;
        let liters = (need * source.water_mass().0)
            .div_ceil(sodium.round() as u128)
            .div_ceil(1_000_000_000);
        // All non-water constituents stay with the raw feed. The old
        // concentration boundary returns and charges its extracted water.
        return Ok(ceil(liters as f64 * costs.liquid_waste_per_kg));
    }
    let target_mass = feed.daily_stock.total()?.0;
    let target_water = feed.daily_stock.water_mass().0;
    let (raw_mass, raw_water, removed_water) = match feed.source.origin {
        Origin::Public if feed.material != Material::Water => return Ok(0),
        Origin::Public | Origin::Lake(_) => {
            let source = if matches!(feed.source.origin, Origin::Lake(_)) {
                &runtime.environment().water_nodes()
                    [&runtime.environment().lake_node().ok_or("lake")?]
                    .stock
            } else {
                let point = runtime.logistics().network().nodes()[&feed.source.node].position;
                let id = runtime
                    .environment()
                    .world_grid()
                    .ok_or("grid")?
                    .water_node_at(point)
                    .ok_or("water source")?;
                &runtime.environment().water_nodes()[&id].stock
            };
            let ionic = feed.material == Material::Brine
                && feed
                    .daily_stock
                    .entries()
                    .keys()
                    .any(|s| s.formula() == "Na^+");
            let mut liters = if ionic {
                0
            } else {
                target_water.div_ceil(1_000_000_000)
            };
            let salt = chemifacta_environment::Chemical::new("NaCl", Phase::Aqueous)?;
            let targets: Vec<(&str, u128)> = if ionic {
                vec![(salt.formula(), target_mass)]
            } else {
                feed.daily_stock
                    .entries()
                    .iter()
                    .map(|(s, m)| (s.formula(), m.0))
                    .collect()
            };
            for (formula, amount) in targets {
                if formula == "H2O" {
                    continue;
                }
                let available: u128 = source
                    .entries()
                    .iter()
                    .filter(|(s, _)| s.formula() == formula)
                    .map(|(_, m)| m.0)
                    .sum();
                if available == 0 {
                    return Err("missing source component".into());
                }
                liters = liters.max(
                    (amount * source.water_mass().0)
                        .div_ceil(available)
                        .div_ceil(1_000_000_000),
                );
            }
            let water = liters * 1_000_000_000;
            let total: u128 = source
                .entries()
                .values()
                .map(|m| m.0 * water / source.water_mass().0)
                .sum();
            (total, water, if ionic { 0 } else { target_water })
        }
        Origin::Deposit(id) => {
            let deposit = region
                .truth()
                .deposits()
                .iter()
                .find(|d| d.id == id)
                .ok_or("deposit")?;
            let principal = chemifacta_environment::Chemical::new(
                deposit.mineral.principal_component().formula(),
                Phase::Solid,
            )?;
            let formula = principal.formula();
            let demand: u128 = feed
                .daily_stock
                .entries()
                .iter()
                .filter(|(s, _)| s.formula() == formula)
                .map(|(_, m)| m.0)
                .sum();
            let available = u128::from(
                deposit
                    .stock
                    .amount(deposit.mineral.principal_component())
                    .0,
            ) * 1_000_000;
            let grams = (demand * u128::from(deposit.remaining()?.0)).div_ceil(available) + 2;
            let mut r = region.clone();
            let ore = r.extract_ore(id, chemifacta_world::Grams(u64::try_from(grams)?))?;
            (u128::from(ore.total()?.0) * 1_000_000, 0, 0)
        }
    };
    let residue = raw_mass.checked_sub(target_mass).ok_or_else(|| {
        format!(
            "purification deficit port={} raw={} target={}",
            feed.port, raw_mass, target_mass
        )
    })?;
    Ok(ceil(
        residue as f64 / 1e9
            * if raw_water > removed_water {
                costs.liquid_waste_per_kg
            } else {
                costs.solid_waste_per_kg
            },
    ))
}

/// Same train operated at a stated daily output (e.g. demand-limited turndown).
/// Caller verifies it does not exceed the independent capacity estimate.
pub fn at_output(
    base: &Case,
    region: &Region,
    runtime: &RegionalIndustry,
    map: &PublicScenario,
    q: f64,
    population: u64,
) -> Result<Case> {
    let metrics = ProcessPlan::solve(
        &ProcessModel::soda()?,
        base.route,
        base.quote.settings.clone(),
    )?
    .metrics;
    let ratio = q / base.quote.product_kg_per_day;
    let mut quote = base.quote.clone();
    quote.product_kg_per_day = q;
    for stock in quote.outputs.values_mut() {
        scale_stock(stock, ratio)?;
    }
    let costs = Costs::bundled()?;
    let workers = 2 * 3;
    let mut expenses = Expenses {
        labor: workers * EconomyConfig::bundled()?.labor_per_equipment_day,
        heat: ceil(metrics.external_heating_gj_per_t * q / 1000.0 * costs.external_heat_per_gj),
        ..Expenses::default()
    };
    let mut disposal = 0.0;
    for (port, stock) in &quote.outputs {
        disposal += kg(stock)?
            * match port.as_str() {
                "cas-residue" | "crystallizer-residue" => costs.solid_waste_per_kg,
                "cacl2-effluent" | "calciner-water" => costs.liquid_waste_per_kg,
                "hcl-emission" => costs.hcl_emission_per_kg,
                _ => 0.0,
            };
    }
    expenses.process_disposal = ceil(disposal);
    for feed in &mut quote.feeds {
        scale_stock(&mut feed.daily_stock, ratio)?;
        let mut request = feed.route.request.clone();
        request.amount = Grams(u64::try_from(
            feed.daily_stock.total()?.0.div_ceil(1_000_000),
        )?);
        feed.route = map.network.route(&map.catalog, &request)?;
        expenses.inbound_transport += feed.route.cost_microcredits.div_ceil(1_000_000);
        expenses.upstream_disposal += upstream_disposal(feed, region, runtime, &costs)?;
        let cost = purchase(feed, &costs)?;
        match feed.material {
            Material::FuelCarbon => expenses.fuel += cost,
            Material::Ammonia => expenses.ammonia += cost,
            _ => expenses.raw += cost,
        }
    }
    let product = vessel(&quote.outputs["product"])?;
    let city = region.truth().cities()[0].position;
    let to = map
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .ok_or("city")?
        .id;
    let freight = map.network.route(
        &map.catalog,
        &FreightRequest {
            from: quote.candidate,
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
    market.set_market_population(population)?;
    market.sell_to_market_with_transport_days("Na2CO3", &product, 0)?;
    market.advance_day(0)?;
    let revenue = market.market_quote("Na2CO3", &product)?.amount;
    quote.operating_silver_per_day = expenses.total() - expenses.outbound_transport;
    let case = Case {
        site: base.site.clone(),
        position: base.position,
        route: base.route,
        recovery: base.recovery,
        population,
        net: revenue as i64 - expenses.total() as i64,
        quote,
        expenses,
        revenue,
        product,
        transport_days: freight.duration_seconds.div_ceil(86400).max(1),
        first_production_day: base.first_production_day,
        model_kg_day: base.model_kg_day,
    };
    Ok(case)
}

fn scale_stock(stock: &mut Stock, ratio: f64) -> Result<()> {
    *stock = Stock::new(stock.entries().iter().map(|(s, m)| {
        (
            s.clone(),
            chemifacta_environment::Micrograms((m.0 as f64 * ratio).round() as u128),
        )
    }))?;
    Ok(())
}
