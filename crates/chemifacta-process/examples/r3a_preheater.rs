//! R3a (docs/core/R3a.md): the still's pre-heater.
//!
//! `bradburn [steam] [seconds] [kelvin]`: the model's pre-heater trays on
//! Bradburn's liquor (Schreib 1906 p.404), per tray, beside the source.
//! `works [ratio]`: the R2-best works with 0..8 pre-heater trays.
use chemifacta_core::{
    ammonia_recovery::{
        AbsorberConditions, AmmoniaRecoveryModel, ContactorDesign, RecoveryConditions,
        ammonia_and_carbonate,
    },
    element::ElementTable,
    mixture::Mixture,
    species::{Phase, Species},
    units::AmountOfSubstance,
};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};

/// Bradburn's tower, Schreib 1906 p.404 (g/L): compartments 21..13.
const BRADBURN_CO2: [f64; 9] = [26.2, 9.0, 3.8, 2.0, 1.2, 0.71, 0.38, 0.20, 0.0];
const BRADBURN_FREE: [f64; 9] = [39.0, 30.7, 23.1, 20.4, 18.5, 16.2, 13.8, 12.1, 12.1];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, default: f64| -> f64 {
        args.get(i).and_then(|a| a.parse().ok()).unwrap_or(default)
    };
    match args.first().map(String::as_str) {
        Some("works") => works(arg(1, 1.1)),
        _ => bradburn(arg(1, 0.3), arg(2, 1800.0), arg(3, 373.15)),
    }
}

fn bradburn(steam: f64, seconds: f64, kelvin: f64) -> Result<(), Box<dyn std::error::Error>> {
    let elements = ElementTable::builtin()?;
    // Inlet (g/L): total 67.2, free 15.0, fixed 52.2 NH3; CO2 39.3. The
    // model's litre is 1 kg of water (the lab's volume rule; no density).
    let fixed = 52.2 / 17.031;
    let free = 15.0 / 17.031;
    let co2 = 39.3 / 44.009;
    let mut liquor = Mixture::new();
    for (f, p, n) in [
        ("H2O", Phase::Liquid, 1.0 / 0.018_015),
        ("Cl-", Phase::Aqueous, fixed),
        ("NH4+", Phase::Aqueous, fixed + free),
        ("HCO3-", Phase::Aqueous, free),
        ("CO2", Phase::Aqueous, co2 - free),
    ] {
        liquor.set_amount(Species::parse(f, p, &elements)?, AmountOfSubstance(n))?;
    }
    let conditions = RecoveryConditions {
        temperature_k: kelvin,
        steam_ratio_kg_per_kg_water: steam,
        contact_time_s: seconds,
        preheater_stages: 9,
        ..RecoveryConditions::improved()
    };
    let model = AmmoniaRecoveryModel::builtin()?;
    let p = model.preheat(&liquor, &conditions)?;
    println!(
        "# steam {steam} kg/kg, {seconds} s, {kelvin} K; tray efficiency {:.4}",
        p.stage_efficiency
    );
    println!(
        "tray,model_co2_g_l,bradburn_co2_g_l,model_free_nh3_g_l,bradburn_free_nh3_g_l,model_ratio,bradburn_ratio"
    );
    let (mut last_model, mut last_source) = (39.3, 39.3);
    for (i, s) in p.stages.iter().enumerate() {
        let model_co2 = s.carbonate_mol * 44.009;
        let model_free = (s.ammonia_mol - fixed) * 17.031;
        let source = BRADBURN_CO2[i];
        println!(
            "{},{model_co2:.4},{source},{model_free:.3},{},{:.3},{}",
            i + 1,
            BRADBURN_FREE[i],
            model_co2 / last_model,
            if source > 0.0 && last_source > 0.0 {
                format!("{:.3}", source / last_source)
            } else {
                "-".into()
            },
        );
        last_model = model_co2;
        last_source = source;
    }
    let (n, c) = ammonia_and_carbonate(&p.liquor, &elements)?;
    println!("# after: ammonia {n:.4} mol, carbonate {c:.3e} mol");
    Ok(())
}

fn works(ratio: f64) -> Result<(), Box<dyn std::error::Error>> {
    let model = ProcessModel::soda()?;
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    println!(
        "trays,limestone_kg_t,kiln_fuel_gj_t,still_heat_gj_t,boiler_fuel_gj_t,steam_kg_t,still_co2_kg_t,lime_stage_carbonate_mol_s,recovery,nh3_makeup_kg_t,fuel_carbon_kg_t,provisional_cost_t"
    );
    for trays in [0, 1, 2, 3, 4, 6, 8] {
        let conditions = RecoveryConditions {
            lime_stage: Default::default(),
            contactor: packed,
            lime_stoichiometric_ratio: ratio,
            temperature_k: 373.15,
            stages: 0,
            stage_efficiency: 0.65,
            steam_ratio_kg_per_kg_water: 0.3,
            contact_time_s: 1800.0,
            absorber: AbsorberConditions {
                contactor: packed,
                stages: 0,
                ..AbsorberConditions::default()
            },
            preheater_stages: trays,
        };
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(conditions),
            ..SodaSettings::default()
        };
        let (_, s, k) = settings.solve(&model, SodaRoute::Solvay)?;
        let per_t = 1000.0 / k.product_kg_s;
        let fuel = |unit: &str| {
            s.units[unit]
                .combustion
                .as_ref()
                .map_or(0.0, |c| c.lower_heating_power.0)
                * per_t
                / 1e9
        };
        let feed = &s.units["ammonia-stripper"]
            .source_feed
            .clone()
            .ok_or("still steam feed")?;
        let water = model.species("H2O", Phase::Liquid)?;
        let steam = feed.rates.amount(&water).0 * model.molar_mass("H2O")? * per_t;
        let recovery_feed = &s.streams["recovery-feed"].rates;
        let preheated = if trays > 0 {
            AmmoniaRecoveryModel::builtin()?
                .preheat(recovery_feed, &conditions)?
                .liquor
        } else {
            recovery_feed.clone()
        };
        let (_, carbonate) = ammonia_and_carbonate(&preheated, &model.elements)?;
        // The still's own heat (the core result; the engine house's boiler
        // covers max(engine steam, this + work)).
        let core = AmmoniaRecoveryModel::builtin()?;
        let result = if trays > 0 {
            core.recover_with_lime_milk(
                recovery_feed,
                &s.streams["slaked-lime"].rates,
                &conditions,
            )?
        } else {
            core.recover(recovery_feed, &conditions)?
        };
        let still_heat = result.heat_required_j * per_t / 1e9;
        println!(
            "{trays},{:.1},{:.4},{still_heat:.4},{:.4},{steam:.1},{:.2},{carbonate:.5},{:.5},{:.3},{:.2},{:.2}",
            k.raw_materials_kg_per_t["CaCO3"],
            fuel("lime-kiln"),
            fuel("ammonia-stripper"),
            k.preheater_co2_kg_per_t.unwrap_or(0.0),
            k.ammonia_recovery_fraction.unwrap_or(0.0),
            k.raw_materials_kg_per_t["NH3-makeup"],
            k.raw_materials_kg_per_t["fuel-carbon"],
            k.provisional_cost_per_t,
        );
    }
    Ok(())
}
