//! R2: same SX1 market, freight, crew, credit and reagent prices, unmodified.
//! Enumerated search is finite, not a global optimization or a knowledge flag.
#[allow(dead_code)]
#[path = "../tests/support/bal1.rs"]
mod calculation;

use chemifacta_core::ammonia_recovery::{ContactorDesign, RecoveryConditions};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};
use std::{fs::File, io::Write};

fn options() -> Vec<(ContactorDesign, u32)> {
    let mut choices = Vec::new();
    for design in [ContactorDesign::SieveTray, ContactorDesign::BubbleCapTray] {
        for stages in [8, 16, 32] {
            choices.push((design, stages));
        }
    }
    for height_m in [2.0, 4.0, 8.0] {
        choices.push((ContactorDesign::Packed { height_m }, 0));
    }
    choices
}
fn label(c: Option<ContactorDesign>) -> &'static str {
    match c {
        None => "legacy",
        Some(ContactorDesign::SieveTray) => "sieve",
        Some(ContactorDesign::BubbleCapTray) => "bubble-cap",
        Some(ContactorDesign::Packed { .. }) => "packing",
    }
}
fn height(c: Option<ContactorDesign>) -> f64 {
    if let Some(ContactorDesign::Packed { height_m }) = c {
        height_m
    } else {
        0.0
    }
}
fn main() -> calculation::Result<()> {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED)?;
    let model = ProcessModel::soda()?;
    let mut search = File::create("tools/r2-search.csv")?;
    writeln!(
        search,
        "site,factor,stripper,strip_stages,strip_height_m,absorber,absorb_stages,absorb_height_m,recovery,kg_day,capital,sales,cost,net,payback_years"
    )?;
    println!(
        "phase,site,factor,stripper,strip_stages,strip_height_m,strip_efficiency,strip_hetp_m,absorber,absorb_stages,absorb_height_m,absorb_efficiency,absorb_hetp_m,recovery,kg_day,capital,ammonia_kg_t,fuel_gj_t,regional_kg_day,export_kg_day,sales,cost,net,payback_years,long_cash0,long_cash365,long_cash730,long_principal_paid,long_interest_paid,long_remaining_principal,first_shortfall"
    );
    for (site, node) in sites {
        for factor in [0.1, 0.25, 0.5, 1.0] {
            let mut before = RecoveryConditions {
                contactor: Some(ContactorDesign::SieveTray),
                ..Default::default()
            };
            before.absorber.contactor = Some(ContactorDesign::SieveTray);
            for phase in ["initial-sieve", "searched"] {
                let conditions: Vec<_> = if phase == "initial-sieve" {
                    vec![before]
                } else {
                    let mut candidates = Vec::new();
                    for (a, na) in options() {
                        for (b, nb) in options() {
                            let mut c = RecoveryConditions::improved();
                            c.contactor = Some(a);
                            c.stages = na;
                            c.absorber.contactor = Some(b);
                            c.absorber.stages = nb;
                            candidates.push(c);
                        }
                    }
                    candidates
                };
                let mut best: Option<(
                    f64,
                    RecoveryConditions,
                    calculation::Case,
                    calculation::sx1::SalesPlan,
                )> = None;
                for c in conditions {
                    let settings = SodaSettings {
                        ammonia_recovery_conditions: Some(c),
                        ..Default::default()
                    };
                    let case = calculation::measure_settings_estimate(
                        &region,
                        &runtime,
                        &map,
                        &site,
                        node,
                        SodaRoute::Solvay,
                        settings,
                        factor,
                    )?;
                    let sales = calculation::sx1::plan(&case, &region, &map)?;
                    let payback = sales.payback_years(&case);
                    writeln!(
                        search,
                        "{site},{factor},{},{},{},{},{},{},{:.12},{:.9},{},{:.9},{},{:.9},{}",
                        label(c.contactor),
                        c.stages,
                        height(c.contactor),
                        label(c.absorber.contactor),
                        c.absorber.stages,
                        height(c.absorber.contactor),
                        case.recovery,
                        case.quote.product_kg_per_day,
                        case.quote.construction_silver,
                        sales.total_revenue(),
                        sales.total_cost(&case),
                        sales.net(&case),
                        payback.map_or("never".into(), |x| format!("{x:.9}"))
                    )?;
                    // Shortest positive payback. If all loss-making, choose
                    // largest operating balance and clearly retain "never".
                    let score = payback.unwrap_or(1e10 - sales.net(&case));
                    if best.as_ref().is_none_or(|(s, _, _, _)| score < *s) {
                        best = Some((score, c, case, sales));
                    }
                }
                let (_, c, case, sales) = best.ok_or("empty search")?;
                let checked = calculation::measure_settings(
                    &region,
                    &runtime,
                    &map,
                    &site,
                    node,
                    SodaRoute::Solvay,
                    SodaSettings {
                        ammonia_recovery_conditions: Some(c),
                        ..Default::default()
                    },
                    factor,
                )?;
                assert_eq!(checked.quote, case.quote);
                assert_eq!(checked.expenses.total(), case.expenses.total());
                assert_eq!(checked.revenue, case.revenue);
                let plan = SodaSettings {
                    ammonia_recovery_conditions: Some(c),
                    ..Default::default()
                }
                .solve(&model, SodaRoute::Solvay)?
                .2;
                let forecast = calculation::forecast_with_exports(&case, "long", &sales)?;
                let cash = |day| {
                    forecast
                        .checkpoints
                        .iter()
                        .find(|(d, _)| *d == day)
                        .unwrap()
                        .1
                };
                let strip = c.contactor_performance()?;
                let absorb = c.absorber.contactor_performance()?;
                println!(
                    "{phase},{site},{factor},{},{},{},{:.9},{:.9},{},{},{},{:.9},{:.9},{:.12},{:.9},{},{:.9},{:.9},{:.9},{:.9},{:.9},{},{:.9},{},{},{},{},{},{},{},{}",
                    label(c.contactor),
                    c.stages,
                    height(c.contactor),
                    strip.stage_efficiency,
                    strip.hetp_m.unwrap_or(0.0),
                    label(c.absorber.contactor),
                    c.absorber.stages,
                    height(c.absorber.contactor),
                    absorb.stage_efficiency,
                    absorb.hetp_m.unwrap_or(0.0),
                    case.recovery,
                    case.quote.product_kg_per_day,
                    case.quote.construction_silver,
                    plan.raw_materials_kg_per_t["NH3-makeup"],
                    plan.fuel_energy_gj_per_t,
                    sales.local_kg,
                    sales.export_kg,
                    sales.total_revenue(),
                    sales.total_cost(&case),
                    sales.net(&case),
                    sales
                        .payback_years(&case)
                        .map_or("never".into(), |x| format!("{x:.9}")),
                    cash(0),
                    cash(365),
                    cash(730),
                    forecast.principal,
                    forecast.interest,
                    forecast.remaining_principal,
                    forecast
                        .first_shortfall
                        .map_or("none".into(), |x| x.to_string())
                );
                eprintln!(
                    "R2 {phase} {site} {factor}: net={:.3}, payback={:?}",
                    sales.net(&case),
                    sales.payback_years(&case)
                );
            }
        }
    }
    Ok(())
}
