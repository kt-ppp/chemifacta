//! PROC5 reproducible regional and one-factor sensitivities. Economic example;
//! source composition from generated truth, no assay/target-purity fitting.
use chemifacta_core::{
    ammonia_recovery::RecoveryConditions, brine_purification::PurificationSettings,
};
use chemifacta_industry::{Costs, Material, ProcessPlan};
use chemifacta_planet::PlanetConfig;
use chemifacta_process::{
    ProcessModel,
    brine_purification::BrinePurificationDesign,
    soda::{SodaRoute, SodaSettings},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = PlanetConfig::bundled()?;
    let m = ProcessModel::soda()?;
    let costs = Costs::bundled()?;
    let ratings = chemifacta_economy::regional::CapacitySettings::bundled()?;
    let water_species = m.species("H2O", chemifacta_core::species::Phase::Liquid)?;
    println!(
        "region,case,lime_kg_t,soda_recycled_kg_t,wet_mud_kg_t,dry_mud_kg_t,carried_kg_t,NaCl_lost_kg_t,NH3_mud_lost_kg_t,NH3_makeup_kg_t,limestone_kg_t,cost_materials_t,cost_disposal_t,purity,product_kg_s,pilot_net_kg_day,gross_before_recycle_kg_day,old_fixed_vessel_kg_day,settler_working_m3,settler_area_m2,total_footprint_m2,purification_installed_silver,wet_bottleneck,thermal_bottleneck,pure_baseline_kg_day,wet_limit_kg_day,thermal_limit_kg_day"
    );
    for region in 1..=6 {
        let r = cfg.generate_region(8141, region)?;
        let salts = r.truth().lakes()[0].stock.salts.components();
        let nacl = salts
            .iter()
            .find(|(s, _)| s.formula() == "NaCl")
            .unwrap()
            .1
            .0 as f64;
        let ratios = salts
            .iter()
            .filter(|(s, _)| s.formula() != "NaCl")
            .map(|(s, v)| (s.formula().to_owned(), v.0 as f64 / nacl))
            .collect();
        let design = BrinePurificationDesign {
            dissolved_salt: false,
            impurities_kg_per_kg_nacl: ratios,
            extra_components_kg_per_kg_nacl: Default::default(),
            charge_uncertainty_c_per_mol_nacl: 0.0,
            conditions: PurificationSettings::bundled()?,
        };
        let cases = if region <= 2 {
            vec![
                "default",
                "dose1",
                "dose1.2",
                "v0.3",
                "v3",
                "liquid0.005",
                "liquid0.03",
            ]
        } else {
            vec!["default"]
        };
        for case in cases {
            let mut p = design.clone();
            match case {
                "dose1" => {
                    p.conditions.lime_stoichiometric_ratio = 1.0;
                    p.conditions.soda_stoichiometric_ratio = 1.0;
                }
                "dose1.2" => {
                    p.conditions.lime_stoichiometric_ratio = 1.2;
                    p.conditions.soda_stoichiometric_ratio = 1.2;
                }
                "v0.3" => p.conditions.settling_velocity_m_s *= 0.3,
                "v3" => p.conditions.settling_velocity_m_s *= 3.0,
                "liquid0.005" => p.conditions.sludge_liquid_fraction = 0.005,
                "liquid0.03" => p.conditions.sludge_liquid_fraction = 0.03,
                _ => {}
            }
            let s = SodaSettings {
                brine_purification: (region != 6).then_some(p),
                ammonia_recovery_conditions: Some(RecoveryConditions::improved()),
                ..Default::default()
            };
            let capacity = ratings.evaluate(
                &m,
                SodaRoute::Solvay,
                &s,
                chemifacta_economy::regional::FactorySize::Pilot,
            )?;
            let pure = ratings.evaluate(
                &m,
                SodaRoute::Solvay,
                &SodaSettings {
                    brine_purification: None,
                    ..s.clone()
                },
                chemifacta_economy::regional::FactorySize::Pilot,
            )?;
            let plan = match ProcessPlan::solve(&m, SodaRoute::Solvay, s) {
                Ok(x) => x,
                Err(e) => {
                    println!("{region},{case},ERROR,{e}");
                    continue;
                }
            };
            let k = plan.metrics;
            let mut material = 0.0;
            let mut disposal = 0.0;
            for d in plan.demands {
                let price = match d.material {
                    Material::Brine => {
                        // Match the real factory's purchase_cost: all raw
                        // non-water constituents at brine-salt price, water
                        // at water price, even on a Brine transport port.
                        let water = k
                            .location_loads
                            .iter()
                            .filter(|l| d.boundary_ports.contains(&l.port))
                            .flat_map(|l| &l.species_kg_per_t_product)
                            .filter(|(s, _)| *s == &water_species)
                            .map(|(_, kg)| kg)
                            .sum::<f64>();
                        material += water * costs.water_per_kg
                            + (d.mass_kg_per_t - water).max(0.0) * costs.brine_salt_per_kg;
                        0.0
                    }
                    Material::Limestone => costs.limestone_per_kg,
                    Material::FuelCarbon | Material::ReducingCarbon => costs.carbon_per_kg,
                    Material::Ammonia => costs.ammonia_per_kg,
                    Material::Water => costs.water_per_kg,
                    Material::CarbonDioxide => costs.co2_per_kg,
                    Material::SolidWaste => {
                        disposal += d.mass_kg_per_t * costs.solid_waste_per_kg;
                        0.0
                    }
                    Material::LiquidWaste => {
                        disposal += d.mass_kg_per_t * costs.liquid_waste_per_kg;
                        0.0
                    }
                    _ => 0.0,
                };
                material += d.mass_kg_per_t * price;
            }
            material += k.external_heating_gj_per_t * costs.external_heat_per_gj;
            let (li, so, wet, dry, carry, na, nh) = k
                .purification
                .as_ref()
                .map(|p| {
                    (
                        p.lime_kg_per_t,
                        p.soda_recycled_kg_per_t,
                        p.wet_sludge_kg_per_t,
                        p.dry_sludge_kg_per_t,
                        p.carried_solid_kg_per_t,
                        p.nacl_equivalent_lost_kg_per_t,
                        p.ammonia_equivalent_lost_kg_per_t,
                    )
                })
                .unwrap_or_default();
            let (v, a, foot, cost, old) = if let Some(g) = &capacity.purification_equipment {
                (
                    g.working_volume_each_m3,
                    g.plan_area_each_m2,
                    g.footprint_m2,
                    g.installed_cost_silver(&m)?,
                    capacity.product_kg_per_day
                        * chemifacta_economy::regional::FactorySize::Pilot
                            .dimensions()
                            .working_volume_m3()
                        / g.residence_min_volume_m3,
                )
            } else {
                (0.0, 0.0, 0.0, 0.0, capacity.product_kg_per_day)
            };
            let old = old.min(capacity.product_kg_per_day);
            let gross = capacity.product_kg_per_day * (1.0 + so / 1000.0);
            println!(
                "{region},{case},{li:.3},{so:.3},{wet:.3},{dry:.3},{carry:.4},{na:.4},{nh:.5},{:.3},{:.3},{material:.2},{disposal:.2},{:.8},{:.8},{:.3},{gross:.3},{old:.3},{v:.6},{a:.6},{foot:.6},{cost:.2},{},{},{:.3},{:.3},{:.3}",
                k.raw_materials_kg_per_t["NH3-makeup"],
                k.raw_materials_kg_per_t["CaCO3"],
                k.product_mass_fraction,
                k.product_kg_s,
                capacity.product_kg_per_day,
                capacity.wet_bottleneck,
                capacity.thermal_bottleneck,
                pure.product_kg_per_day,
                capacity.volume_limit_kg_per_day,
                capacity.heat_limit_kg_per_day
            );
        }
    }
    Ok(())
}
