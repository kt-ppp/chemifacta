use chemifacta_core::ammonia_recovery::{
    AmmoniaRecoveryModel, LimeModelQuality, RecoveryConditions,
};
use chemifacta_core::species::Phase;
use chemifacta_process::{
    ProcessModel,
    soda::{SodaRoute, SodaSettings},
};

#[test]
fn w_is_finite_source_water_and_factory_calls_the_same_core_for_every_scale() {
    let model = ProcessModel::soda().unwrap();
    for preheater_stages in [0, 4] {
        for scale in [0.1, 1.0] {
            for w in [0.2, 0.25, 0.3] {
                let mut c = RecoveryConditions {
                    preheater_stages,
                    ..RecoveryConditions::improved()
                };
                c.lime_stage.solids_mass_fraction = w;
                let s = SodaSettings {
                    flow_scale: scale,
                    ammonia_recovery_conditions: Some(c),
                    ..Default::default()
                };
                let (_, state, k) = s.solve(&model, SodaRoute::Solvay).unwrap();
                let milk = &state.streams["slaked-lime"].rates;
                let kg = |f, p| {
                    milk.amount(&model.species(f, p).unwrap()).0 * model.molar_mass(f).unwrap()
                };
                let solid = kg("Ca(OH)2", Phase::Solid);
                let water = kg("H2O", Phase::Liquid);
                assert!((solid / (solid + water) - w).abs() < 1e-12);
                let core = AmmoniaRecoveryModel::builtin().unwrap();
                let feed = &state.streams["recovery-feed"].rates;
                let result = if preheater_stages == 0 {
                    core.recover(feed, &c)
                } else {
                    core.recover_with_lime_milk(feed, milk, &c)
                }
                .unwrap();
                assert!(
                    (result.recovery_fraction - k.ammonia_recovery_fraction.unwrap()).abs() < 1e-12
                );
                assert_eq!(result.residual, state.streams["cacl2-effluent"].rates);
                assert_eq!(
                    result.lime_model_quality,
                    Some(LimeModelQuality::UnvalidatedElectrolyteExtrapolation)
                );
                assert!(result.energy_residual_j.abs() < 1e-6);
                let source = &state.units["slaking-water-intake"]
                    .source_feed
                    .as_ref()
                    .unwrap()
                    .rates;
                let inlet = source
                    .amount(&model.species("H2O", Phase::Liquid).unwrap())
                    .0;
                let cao = state.streams["quicklime-hot"]
                    .rates
                    .amount(&model.species("CaO", Phase::Solid).unwrap())
                    .0;
                assert!((inlet - cao - water / model.molar_mass("H2O").unwrap()).abs() < 1e-10);
            }
        }
    }
}

#[test]
fn physical_residence_and_milk_concentration_change_chemistry_not_a_knowledge_flag() {
    let model = ProcessModel::soda().unwrap();
    let solve = |tau| {
        let mut c = RecoveryConditions::improved();
        c.lime_stage.residence_time_s = tau;
        SodaSettings {
            ammonia_recovery_conditions: Some(c),
            ..Default::default()
        }
        .solve(&model, SodaRoute::Solvay)
        .unwrap()
    };
    let (_, a, ka) = solve(900.0);
    let (_, b, kb) = solve(3600.0);
    assert!(kb.ammonia_recovery_fraction.unwrap() > ka.ammonia_recovery_fraction.unwrap());
    assert_eq!(a.streams["limestone"], b.streams["limestone"]);
    assert_eq!(a.streams["slaking-water"], b.streams["slaking-water"]);
    assert!(kb.raw_materials_kg_per_t["NH3-makeup"] < ka.raw_materials_kg_per_t["NH3-makeup"]);
}
