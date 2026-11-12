use chemifacta_core::{
    ammonia_recovery::{AmmoniaRecoveryModel, RecoveryConditions},
    species::Phase,
};
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};

fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() < 1e-7 + 1e-8 * a.abs().max(b.abs()),
        "{a} != {b}"
    );
}

#[test]
fn r2_all_stripper_and_absorber_formats_drive_the_same_finite_model() {
    use chemifacta_core::ammonia_recovery::ContactorDesign::*;
    let m = ProcessModel::soda().unwrap();
    let core = AmmoniaRecoveryModel::builtin().unwrap();
    for a in [SieveTray, BubbleCapTray, Packed { height_m: 4.0 }] {
        for b in [SieveTray, BubbleCapTray, Packed { height_m: 4.0 }] {
            let mut c = RecoveryConditions::improved();
            c.contactor = Some(a);
            c.absorber.contactor = Some(b);
            let (_, state, metrics) = SodaSettings {
                ammonia_recovery_conditions: Some(c),
                ..Default::default()
            }
            .solve(&m, SodaRoute::Solvay)
            .unwrap();
            assert!(state.balance.closes(1e-8, 1e-8));
            let r = core
                .recover(&state.streams["recovery-feed"].rates, &c)
                .unwrap();
            close(
                metrics.ammonia_recovery_fraction.unwrap(),
                r.recovery_fraction,
            );
            assert_eq!(state.streams["ammonia-recycle"].rates, r.recovered);
            assert_eq!(state.streams["ammonia-vent"].rates, r.vent);
        }
    }
}

#[test]
fn shared_core_drives_actual_factory_and_all_boundaries_close() {
    let m = ProcessModel::soda().unwrap();
    let core = AmmoniaRecoveryModel::builtin().unwrap();
    for conditions in [
        RecoveryConditions::default(),
        RecoveryConditions::improved(),
    ] {
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(conditions),
            ..Default::default()
        };
        let (graph, state, metrics) = settings.solve(&m, SodaRoute::Solvay).unwrap();
        assert!(state.balance.closes(1e-8, 1e-8));
        for node in &graph.nodes {
            let inputs: Vec<_> = node
                .inputs
                .iter()
                .map(|id| state.streams[id].clone())
                .collect();
            assert!(
                state.units[&node.id]
                    .balance(&m, &inputs)
                    .unwrap()
                    .closes(1e-8, 1e-8),
                "{}",
                node.id
            );
        }
        let r = core
            .recover(&state.streams["recovery-feed"].rates, &conditions)
            .unwrap();
        close(
            metrics.ammonia_recovery_fraction.unwrap(),
            r.recovery_fraction,
        );
        close(
            metrics.ammonia_stripping_recovery_fraction.unwrap(),
            r.stripping_recovery_fraction,
        );
        assert_eq!(state.streams["ammonia-recycle"].rates, r.recovered);
        assert_eq!(state.streams["cacl2-effluent"].rates, r.residual);
        assert_eq!(state.streams["ammonia-vent"].rates, r.vent);
        assert_eq!(
            state.units["ammonia-stripper"]
                .source_feed
                .as_ref()
                .unwrap()
                .rates,
            r.steam_feed
        );
        let wet_in: f64 = metrics
            .location_loads
            .iter()
            .filter(|p| p.incoming)
            .map(|p| p.mass_kg_per_t_product)
            .sum();
        let wet_out: f64 = metrics
            .location_loads
            .iter()
            .filter(|p| !p.incoming)
            .map(|p| p.mass_kg_per_t_product)
            .sum();
        close(wet_in, wet_out);
        assert!(
            metrics
                .location_loads
                .iter()
                .any(|p| p.port == "ammonia-stripper:feed" && p.incoming)
        );
        assert!(
            metrics
                .location_loads
                .iter()
                .any(|p| p.port == "ammonia-vent" && !p.transport_required)
        );
        close(
            metrics.byproducts_kg_per_t["NH3-lost"],
            metrics.byproducts_kg_per_t["NH3-residual"] + metrics.byproducts_kg_per_t["NH3-vent"],
        );
        close(
            metrics.raw_materials_kg_per_t["NH3-makeup"],
            metrics.byproducts_kg_per_t["NH3-lost"],
        );
        eprintln!(
            "factory recovery={:?}, makeup={}, fuel={}",
            metrics.ammonia_recovery_fraction,
            metrics.raw_materials_kg_per_t["NH3-makeup"],
            metrics.fuel_energy_gj_per_t
        );
    }
}

/// PROC1: the pre-PROC1 compatibility mode (old saves store 0.45/0.65),
/// which keeps the published M12b/R1 fuel figures.
fn pre_proc1(settings: SodaSettings) -> SodaSettings {
    SodaSettings {
        leblanc_furnace_efficiency: 0.45,
        solvay_furnace_efficiency: 0.65,
        fuel_model_revision: 0,
        ..settings
    }
}

#[test]
fn legacy_fixtures_remain_reproducible_and_new_conditions_ignore_old_scalar() {
    let m = ProcessModel::soda().unwrap();
    let legacy = SodaSettings::default();
    assert!(legacy.ammonia_recovery_conditions.is_none());
    let (_, _, a) = legacy.solve(&m, SodaRoute::Solvay).unwrap();
    assert_eq!(a.ammonia_recovery_fraction, None);
    // Published M12b table has six decimal places.
    assert!((a.raw_materials_kg_per_t["NH3-makeup"] - 7.039801).abs() < 5e-7);
    let (_, _, pre) = pre_proc1(legacy.clone())
        .solve(&m, SodaRoute::Solvay)
        .unwrap();
    assert!((pre.fuel_energy_gj_per_t - 8.937540).abs() < 5e-7);
    let mut new = SodaSettings {
        ammonia_recovery_conditions: Some(RecoveryConditions::default()),
        ..legacy
    };
    let (_, state_a, metrics_a) = new.solve(&m, SodaRoute::Solvay).unwrap();
    new.ammonia_recovery = f64::NAN;
    let (_, state_b, metrics_b) = new.solve(&m, SodaRoute::Solvay).unwrap();
    assert_eq!(metrics_a, metrics_b);
    assert_eq!(state_a.streams, state_b.streams);
    assert_eq!(state_a.units, state_b.units);
}

#[test]
fn explicit_r1_conditions_keep_the_published_r1_mass_and_fuel_fixtures() {
    let model = ProcessModel::soda().unwrap();
    // docs/r1/R1.md published precision; never regenerate/tune these to R2.
    for (conditions, recovery, makeup, fuel) in [
        (
            RecoveryConditions::default(),
            0.2379987322,
            268.216854,
            10.365496,
        ),
        (
            RecoveryConditions::improved(),
            0.9068433503,
            32.790213,
            15.579143,
        ),
    ] {
        // PROC2's wet cake takes water from the still feed; the published R1
        // mass figures are those of the PROC1 rules (revision 0).
        let settings = SodaSettings {
            ammonia_recovery_conditions: Some(conditions),
            fuel_model_revision: 0,
            ..Default::default()
        };
        let (_, _, metrics) = settings.solve(&model, SodaRoute::Solvay).unwrap();
        assert!((metrics.ammonia_recovery_fraction.unwrap() - recovery).abs() < 1e-10);
        assert!((metrics.raw_materials_kg_per_t["NH3-makeup"] - makeup).abs() < 5e-7);
        // PROC1 changed the fuel rules; the R1 figure is the pre-PROC1 model.
        let (_, _, pre) = pre_proc1(settings.clone())
            .solve(&model, SodaRoute::Solvay)
            .unwrap();
        assert!((pre.fuel_energy_gj_per_t - fuel).abs() < 5e-7);
    }
}

#[test]
fn stronger_conditions_reduce_real_makeup_and_increase_utility_load() {
    let m = ProcessModel::soda().unwrap();
    let solve = |conditions| {
        SodaSettings {
            ammonia_recovery_conditions: Some(conditions),
            ..Default::default()
        }
        .solve(&m, SodaRoute::Solvay)
        .unwrap()
        .2
    };
    let before = solve(RecoveryConditions::default());
    let after = solve(RecoveryConditions::improved());
    assert!(after.ammonia_recovery_fraction > before.ammonia_recovery_fraction);
    assert!(
        after.raw_materials_kg_per_t["NH3-makeup"] < before.raw_materials_kg_per_t["NH3-makeup"]
    );
    assert!(after.raw_materials_kg_per_t["CaCO3"] > before.raw_materials_kg_per_t["CaCO3"]);
    assert!(after.raw_materials_kg_per_t["water"] > before.raw_materials_kg_per_t["water"]);
    assert!(after.fuel_energy_gj_per_t > before.fuel_energy_gj_per_t);
}

#[test]
fn finite_lime_shortage_and_scale_are_conservative() {
    let m = ProcessModel::soda().unwrap();
    let conditions = RecoveryConditions {
        lime_stoichiometric_ratio: 0.5,
        ..RecoveryConditions::default()
    };
    let mut reference = None;
    for scale in [0.1, 1.0, 10.0] {
        // The PROC2 rule (revision 2) caps the charged lime at the ratio;
        // since PROC3 all metered lime reacts and the train is never short
        // (tests/all/proc3.rs).
        let settings = SodaSettings {
            flow_scale: scale,
            ammonia_recovery_conditions: Some(conditions),
            fuel_model_revision: 2,
            ..Default::default()
        };
        let (_, state, metrics) = settings.solve(&m, SodaRoute::Solvay).unwrap();
        assert!(state.balance.closes(1e-8, 1e-8));
        assert!(
            state.streams["cacl2-effluent"]
                .rates
                .amount(&m.species("NH4+", Phase::Aqueous).unwrap())
                .0
                > 0.0
        );
        if let Some((rate, heat, makeup)) = reference {
            close(rate, metrics.ammonia_recovery_fraction.unwrap());
            close(heat, metrics.fuel_energy_gj_per_t);
            close(makeup, metrics.raw_materials_kg_per_t["NH3-makeup"]);
        }
        reference = Some((
            metrics.ammonia_recovery_fraction.unwrap(),
            metrics.fuel_energy_gj_per_t,
            metrics.raw_materials_kg_per_t["NH3-makeup"],
        ));
    }
}
