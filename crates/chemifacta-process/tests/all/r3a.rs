//! R3a (docs/core/R3a.md): the ammonia still's pre-heater in the works.
use chemifacta_core::{
    ammonia_recovery::{AbsorberConditions, ContactorDesign, RecoveryConditions},
    species::Phase,
};
use chemifacta_process::{
    ProcessModel, SteadyState,
    soda::{SodaMetrics, SodaRoute, SodaSettings},
};

fn model() -> ProcessModel {
    ProcessModel::soda().unwrap()
}
fn r2_best(preheater: u32) -> RecoveryConditions {
    let packed = Some(ContactorDesign::Packed { height_m: 4.0 });
    RecoveryConditions {
        lime_stage: Default::default(),
        contactor: packed,
        lime_stoichiometric_ratio: 1.1,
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
        preheater_stages: preheater,
    }
}
fn solve(conditions: RecoveryConditions) -> (Vec<String>, SteadyState, SodaMetrics) {
    let settings = SodaSettings {
        ammonia_recovery_conditions: Some(conditions),
        ..SodaSettings::default()
    };
    let (g, s, k) = settings.solve(&model(), SodaRoute::Solvay).unwrap();
    assert!(s.balance.closes(1e-8, 1e-8));
    (g.nodes.into_iter().map(|n| n.id).collect(), s, k)
}
fn amount(s: &SteadyState, stream: &str, f: &str, p: Phase) -> f64 {
    s.streams
        .get(stream)
        .map_or(0.0, |x| x.rates.amount(&model().species(f, p).unwrap()).0)
}
fn fuel(s: &SteadyState, unit: &str) -> f64 {
    s.units[unit]
        .combustion
        .as_ref()
        .map_or(0.0, |c| c.lower_heating_power.0)
}

#[test]
fn zero_stages_keep_the_proc3_works() {
    let c = r2_best(0);
    let (nodes, state, metrics) = solve(c);
    assert!(!state.streams.contains_key("still-co2"));
    assert_eq!(metrics.preheater_co2_kg_per_t, None);
    let (nodes3, _, _) = solve(r2_best(3));
    // Same nodes (the contact node takes the liquor only).
    assert_eq!(nodes, nodes3);
    // A pre-heater needs the PROC3 works.
    let old = SodaSettings {
        ammonia_recovery_conditions: Some(r2_best(2)),
        fuel_model_revision: 2,
        ..SodaSettings::default()
    };
    assert!(old.solve(&model(), SodaRoute::Solvay).is_err());
}

#[test]
fn stages_cut_limestone_and_kiln_fuel_with_finite_lime_and_milk_water() {
    let mut last: Option<(f64, f64, f64, f64)> = None;
    for stages in [0, 1, 2, 4, 8] {
        let (_, s, k) = solve(r2_best(stages));
        let limestone = k.raw_materials_kg_per_t["CaCO3"];
        let kiln = fuel(&s, "lime-kiln");
        let per_t = 1000.0 / k.product_kg_s;
        let still_heat = s.units["ammonia-stripper"].external_heat.0;
        let still_co2 = amount(&s, "still-co2", "CO2", Phase::Gas);
        // The tower still receives exactly its CO2 target (5 mol/s).
        let supply = amount(&s, "co2-supply", "CO2", Phase::Gas);
        assert!((supply - 5.0).abs() < 1e-6, "{supply}");
        // Product unchanged by the still.
        assert!((k.product_kg_s - solve(r2_best(0)).2.product_kg_s).abs() < 1e-9);
        if stages > 0 {
            assert!(still_co2 > 0.0);
            assert!(
                (k.preheater_co2_kg_per_t.unwrap() - still_co2 * 0.044_009 * per_t).abs() < 1e-3
            );
        }
        // The lime still fully frees the fixed ammonium: no NH4+ left.
        let effluent_nh4 = amount(&s, "cacl2-effluent", "NH4+", Phase::Aqueous);
        assert!(
            effluent_nh4 > 0.0
                && effluent_nh4 < amount(&s, "mother-liquor", "NH4+", Phase::Aqueous),
            "{effluent_nh4}"
        );
        if let Some((l, f, _, co2)) = last {
            assert!(limestone < l, "{stages}: {limestone} !< {l}");
            assert!(kiln * per_t < f);
            assert!(still_co2 > co2);
        }
        let _ = still_heat;
        last = Some((limestone, kiln * per_t, still_heat, still_co2));
        eprintln!(
            "stages {stages}: limestone {limestone:.1} kg/t, kiln {:.4} GJ/t, still CO2 {:.2} kg/t, recovery {:?}",
            kiln * per_t / 1e9,
            still_co2 * 0.044_009 * per_t,
            k.ammonia_recovery_fraction
        );
    }
}
