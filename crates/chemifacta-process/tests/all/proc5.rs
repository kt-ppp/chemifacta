use chemifacta_core::brine_purification::PurificationSettings;
use chemifacta_process::{
    ProcessModel,
    brine_purification::BrinePurificationDesign,
    soda::{SodaRoute, SodaSettings},
};
fn settings() -> SodaSettings {
    SodaSettings {
        brine_purification: Some(BrinePurificationDesign {
            dissolved_salt: false,
            impurities_kg_per_kg_nacl: [
                ("MgCl2", 17.84 / 52.628),
                ("CaCl2", 9.812 / 52.628),
                ("Na2SO4", 15.164 / 52.628),
            ]
            .map(|(k, v)| (k.to_owned(), v))
            .into(),
            extra_components_kg_per_kg_nacl: Default::default(),
            charge_uncertainty_c_per_mol_nacl: 0.0,
            conditions: PurificationSettings::bundled().unwrap(),
        }),
        ..Default::default()
    }
}
#[test]
fn closed_soda_and_lime_recycles_leave_impurities_in_actual_outputs() {
    let model = ProcessModel::soda().unwrap();
    let (graph, state, k) = settings().solve(&model, SodaRoute::Solvay).unwrap();
    eprintln!(
        "product {} raw {:?}",
        k.product_kg_s, k.raw_materials_kg_per_t
    );
    assert!(state.balance.closes(1e-8, 1e-8));
    for node in &graph.nodes {
        let inputs = node
            .inputs
            .iter()
            .map(|id| state.streams[id].clone())
            .collect::<Vec<_>>();
        assert!(
            state.units[&node.id]
                .balance(&model, &inputs)
                .unwrap()
                .closes(1e-8, 1e-8),
            "{}",
            node.id
        );
    }
    assert!(
        state.streams["purification-sludge"]
            .mass_flow(&model)
            .unwrap()
            .0
            > 0.0
    );
    assert!(
        state.streams["purification-soda"]
            .mass_flow(&model)
            .unwrap()
            .0
            > 0.0
    );
}
#[test]
fn finite_recovery_temperature_and_purification_limits_close_every_boundary() {
    use chemifacta_core::{
        ammonia_recovery::RecoveryConditions, brine_purification::PurificationMethod,
    };
    let m = ProcessModel::soda().unwrap();
    for mode in ["finite", "none", "zero", "excess", "pure", "30C"] {
        let mut s = settings();
        s.ammonia_recovery_conditions = Some(RecoveryConditions::improved());
        let p = s.brine_purification.as_mut().unwrap();
        // Low-impurity limit stays inside the Pitzer I<=12 mol/kg envelope,
        // even without purification; region-1 purified closure is above.
        for v in p.impurities_kg_per_kg_nacl.values_mut() {
            *v *= 0.1;
        }
        match mode {
            "none" => p.conditions.method = PurificationMethod::Bypass,
            "zero" => {
                p.conditions.lime_stoichiometric_ratio = 0.0;
                p.conditions.soda_stoichiometric_ratio = 0.0;
            }
            "excess" => {
                p.conditions.lime_stoichiometric_ratio = 1.2;
                p.conditions.soda_stoichiometric_ratio = 1.2;
            }
            "pure" => p.impurities_kg_per_kg_nacl.clear(),
            "30C" => s.carbonation_temperature_k = 303.15,
            _ => {}
        }
        let (g, state, k) = s
            .solve(&m, SodaRoute::Solvay)
            .unwrap_or_else(|e| panic!("{mode}: {e}"));
        assert!(state.balance.closes(1e-8, 1e-8), "{mode}");
        assert!(
            k.product_kg_s > 0.0 && k.product_mass_fraction > 0.0 && k.product_mass_fraction <= 1.0
        );
        for n in g.nodes {
            let inputs = n
                .inputs
                .iter()
                .map(|id| state.streams[id].clone())
                .collect::<Vec<_>>();
            assert!(
                state.units[&n.id]
                    .balance(&m, &inputs)
                    .unwrap()
                    .closes(1e-8, 1e-8),
                "{mode}: {}",
                n.id
            );
        }
        if mode == "none" || mode == "pure" {
            assert_eq!(k.purification.unwrap().lime_kg_per_t, 0.0);
        }
    }
}
