//! Reproduce R1 using the unchanged SX1 market, freight and credit scenario.
#[allow(dead_code)]
#[path = "../tests/support/bal1.rs"]
mod calculation;

use chemifacta_core::ammonia_recovery::RecoveryConditions;
use chemifacta_industry::ProcessPlan;
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};

fn main() -> calculation::Result<()> {
    let (region, runtime, map, sites) = calculation::fixture(calculation::SEED)?;
    println!(
        "site,method,conditions,recovery,lime_ratio,temperature_k,stages,stage_efficiency,steam_ratio,contact_time_s,absorber_temperature_k,absorber_stages,absorber_efficiency,absorber_water_ratio,factor,kg_day,capital,limestone_kg_t,water_kg_t,stripper_makeup_water_kg_t,ammonia_kg_t,fuel_carbon_kg_t,fuel_gj_t,external_heat_gj_t,regional_kg_day,export_kg_day,regional_sales,export_sales,sales,cost,raw,fuel,ammonia,heat,process_disposal,upstream_disposal,inbound,outbound,labor,net,payback_years,loan,borrowed,cash0,cash30,cash90,cash180,cash365,cash730,principal_paid,interest_paid,remaining_principal,first_shortfall"
    );
    let model = ProcessModel::soda()?;
    for (site, node) in sites {
        for route in [SodaRoute::Leblanc, SodaRoute::Solvay] {
            for (name, conditions) in [
                ("default", RecoveryConditions::default()),
                ("improved", RecoveryConditions::improved()),
            ] {
                let settings = SodaSettings {
                    ammonia_recovery_conditions: Some(conditions),
                    ..Default::default()
                };
                let plan = ProcessPlan::solve(&model, route, settings.clone())?;
                let raw = &plan.metrics.raw_materials_kg_per_t;
                let steam_water = plan
                    .metrics
                    .location_loads
                    .iter()
                    .filter(|l| l.incoming && l.port == "ammonia-stripper:feed")
                    .map(|l| l.mass_kg_per_t_product)
                    .sum::<f64>();
                for factor in [0.1, 0.25, 0.5, 1.0] {
                    let case = calculation::measure_settings(
                        &region,
                        &runtime,
                        &map,
                        &site,
                        node,
                        route,
                        settings.clone(),
                        factor,
                    )?;
                    let sales = calculation::sx1::plan(&case, &region, &map)?;
                    // Independent credit histories share immutable physical
                    // inputs. Collect in declared order for reproducible CSV.
                    let forecasts = std::thread::scope(|scope| {
                        ["small", "medium", "large", "long"]
                            .map(|loan| {
                                let case = &case;
                                let sales = &sales;
                                (
                                    loan,
                                    scope.spawn(move || {
                                        calculation::forecast_with_exports(case, loan, sales)
                                            .map_err(|e| e.to_string())
                                    }),
                                )
                            })
                            .map(|(loan, handle)| {
                                (loan, handle.join().expect("forecast worker panicked"))
                            })
                    });
                    for (loan, forecast) in forecasts {
                        let forecast =
                            forecast.map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
                        let cash = |day| {
                            forecast
                                .checkpoints
                                .iter()
                                .find(|(d, _)| *d == day)
                                .unwrap()
                                .1
                        };
                        let mut row = vec![
                            site.clone(),
                            case.method().into(),
                            name.into(),
                            plan.metrics
                                .ammonia_recovery_fraction
                                .map_or(String::new(), |r| format!("{r:.12}")),
                        ];
                        row.extend(
                            [
                                conditions.lime_stoichiometric_ratio,
                                conditions.temperature_k,
                                f64::from(conditions.stages),
                                conditions.stage_efficiency,
                                conditions.steam_ratio_kg_per_kg_water,
                                conditions.contact_time_s,
                                conditions.absorber.temperature_k,
                                f64::from(conditions.absorber.stages),
                                conditions.absorber.stage_efficiency,
                                conditions.absorber.water_ratio_kg_per_kg_feed_water,
                                factor,
                                case.quote.product_kg_per_day,
                            ]
                            .map(|v| format!("{v:.9}")),
                        );
                        row.push(case.quote.construction_silver.to_string());
                        row.extend(
                            [
                                raw["CaCO3"],
                                raw["water"],
                                steam_water,
                                raw["NH3-makeup"],
                                raw["fuel-carbon"],
                                plan.metrics.fuel_energy_gj_per_t,
                                plan.metrics.external_heating_gj_per_t,
                                sales.local_kg,
                                sales.export_kg,
                                sales.regional_revenue,
                                sales.export_revenue,
                                sales.total_revenue(),
                            ]
                            .map(|v| format!("{v:.9}")),
                        );
                        row.extend(
                            [
                                sales.total_cost(&case),
                                case.expenses.raw,
                                case.expenses.fuel,
                                case.expenses.ammonia,
                                case.expenses.heat,
                                case.expenses.process_disposal,
                                case.expenses.upstream_disposal,
                                case.expenses.inbound_transport,
                                sales.outbound_cost,
                                case.expenses.labor,
                            ]
                            .map(|v| v.to_string()),
                        );
                        row.push(format!("{:.9}", sales.net(&case)));
                        row.push(
                            sales
                                .payback_years(&case)
                                .map_or("never".into(), |v| format!("{v:.9}")),
                        );
                        row.push(loan.into());
                        row.push(forecast.borrowed_principal.to_string());
                        row.extend([0, 30, 90, 180, 365, 730].map(|day| cash(day).to_string()));
                        row.extend(
                            [
                                forecast.principal,
                                forecast.interest,
                                forecast.remaining_principal,
                            ]
                            .map(|v| v.to_string()),
                        );
                        row.push(
                            forecast
                                .first_shortfall
                                .map_or("none".into(), |day| day.to_string()),
                        );
                        println!("{}", row.join(","));
                    }
                }
            }
        }
    }
    Ok(())
}
