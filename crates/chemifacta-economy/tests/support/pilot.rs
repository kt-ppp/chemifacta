use chemifacta_economy::{Economy, EconomyConfig};
use chemifacta_lab::{ChemicalAmount, Vessel, VesselSpec};
use chemifacta_process::{
    ProcessModel, SolveOptions, Unit,
    salt::{SaltSettings, metrics},
};

pub struct Calculation {
    pub product_kg_day: f64,
    pub purity: f64,
    pub fuel_kg_day: f64,
    pub brine_kg_day: f64,
    pub revenue: u64,
    pub fuel_cost: u64,
    pub raw_cost: u64,
    pub labor_cost: u64,
    pub construction: u64,
    pub net: i64,
    pub payback_years: Option<f64>,
}

/// The same 11 placed units as the M9 standard layout. The M7 wash supply
/// and recycle mixer are adapter-internal nodes, not extra placed equipment.
pub fn measure(improved: bool) -> Result<Calculation, Box<dyn std::error::Error>> {
    let model = ProcessModel::builtin()?;
    let mut settings = SaltSettings::default();
    if improved {
        settings.fresh_water_kg_s = 0.04;
        settings.purge_fraction = 0.4;
        settings.retained_liquid_fraction = 0.02;
        settings.wash_water_kg_s = 0.00004;
    }
    let mut graph = settings.flowsheet(&model)?;
    if improved {
        for node in &mut graph.nodes {
            if let Unit::Evaporate { heater, .. } | Unit::Dry { heater } = &mut node.unit {
                heater.fuel_id = "coal".into();
                heater.fuel_kg_s = match node.id.as_str() {
                    "preconcentrator" => 0.0045,
                    "evaporator" => 0.00045,
                    "dryer" => 0.0001,
                    _ => unreachable!(),
                };
            }
        }
    }
    let state = graph.solve(&model, SolveOptions::default())?;
    assert!(state.balance.closes(1e-8, 1e-8));
    let m = metrics(&model, &graph, &state)?;
    let product = &state.streams["product"];
    let mut lot = Vessel::empty(VesselSpec::beaker(1e6));
    lot.inventory = product
        .rates
        .amounts()
        .iter()
        .map(|(species, amount)| {
            let mut formula = String::new();
            for (element, count) in species.formula().composition() {
                formula.push_str(element);
                if *count != 1 {
                    formula.push_str(&count.to_string());
                }
            }
            let charge = species.formula().charge_number();
            if charge != 0 {
                formula.push_str(&format!(
                    "^{}{}",
                    charge.unsigned_abs(),
                    if charge > 0 { '+' } else { '-' }
                ));
            }
            ChemicalAmount {
                formula,
                phase: match species.phase() {
                    chemifacta_core::species::Phase::Solid => chemifacta_lab::Phase::Solid,
                    chemifacta_core::species::Phase::Liquid => chemifacta_lab::Phase::Liquid,
                    chemifacta_core::species::Phase::Gas => chemifacta_lab::Phase::Gas,
                    chemifacta_core::species::Phase::Aqueous => chemifacta_lab::Phase::Aqueous,
                },
                mol: amount.0 * 86400.0,
            }
        })
        .collect();
    let config = EconomyConfig::bundled()?;
    let economy = Economy::new(42)?;
    // Sustainable daily sales: yesterday's identical lot already weighs on
    // today's price, not a one-time sale into an empty market.
    let mut selling = economy.clone();
    if selling.market_quote("NaCl", &lot)?.amount > 0 {
        selling.sell_to_market_with_transport_days("NaCl", &lot, 0)?;
    }
    selling.advance_day(0)?;
    let revenue = selling.market_quote("NaCl", &lot)?.amount;
    let fuel_kg_day = m.fuel.0 * 86400.0;
    let brine_kg_day = state.streams["fresh"].mass_flow(&model)?.0 * 86400.0;
    let price = |item: &str| {
        config
            .operating_prices
            .iter()
            .find(|p| p.item == item)
            .unwrap()
            .silver_per_kg
    };
    let fuel_cost = (fuel_kg_day * price("fuel")).ceil() as u64;
    let raw_cost = (brine_kg_day * price("brine")).ceil() as u64
        + if settings.wash_water_kg_s > 0.0 {
            (settings.wash_water_kg_s * 86400.0 * price("water")).ceil() as u64
        } else {
            0
        };
    let labor_cost = 11 * config.labor_per_equipment_day;
    // The UI charges ceil(sum(after) - sum(before)) for the whole layout.
    let construction = economy.construction_cost(
        11.0 * settings.flowsheet(&model)?.nodes[0]
            .dimensions
            .equipment_cost(&model)?,
    )?;
    let net = revenue as i64 - fuel_cost as i64 - raw_cost as i64 - labor_cost as i64;
    Ok(Calculation {
        product_kg_day: m.product.0 * 86400.0,
        purity: m.assay.purity,
        fuel_kg_day,
        brine_kg_day,
        revenue,
        fuel_cost,
        raw_cost,
        labor_cost,
        construction,
        net,
        payback_years: (net > 0).then(|| {
            construction as f64 / net as f64 / config.market.as_ref().unwrap().days_per_year as f64
        }),
    })
}
