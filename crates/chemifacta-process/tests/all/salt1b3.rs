//! SALT1b-3 (docs/process/SALT1b.md): the sulfate route on an impure salt.
//! The salt is dried in the salt-cake furnace (its water leaves with the HCl
//! and condenses with it), the chlorides of Mg and Ca take their own acid to
//! sulfates and HCl, the salt's sodium sulfate joins the salt cake (with its
//! limestone and coal), the inert solids leave with the residue, and the
//! product stays Na2CO3. Element, charge and energy balances close.
use chemifacta_core::species::Phase;
use chemifacta_process::{
    ProcessModel,
    soda::{SaltFeedDesign, SodaRoute, SodaSettings},
};
use std::collections::BTreeMap;

fn traditional_salt() -> SaltFeedDesign {
    // About region 1's merchant salt (SALT1b-2, 10.1), per kg of NaCl.
    SaltFeedDesign {
        impurities_kg_per_kg_nacl: BTreeMap::from([
            ("MgCl2".into(), 0.031),
            ("CaCl2".into(), 0.004),
            ("Na2SO4".into(), 0.005),
            ("CaSO4".into(), 0.006),
            ("MgSO4".into(), 0.002),
            ("KCl".into(), 0.002),
        ]),
        water_kg_per_kg_nacl: 0.124,
    }
}

fn mol(
    state: &chemifacta_process::SteadyState,
    stream: &str,
    f: &str,
    p: Phase,
    m: &ProcessModel,
) -> f64 {
    state.streams[stream]
        .rates
        .amount(&m.species(f, p).unwrap())
        .0
}

#[test]
fn an_impure_salt_takes_acid_for_its_chlorides_and_leaves_inert_solids() {
    let model = ProcessModel::soda().unwrap();
    let pure = SodaSettings::default();
    let impure = SodaSettings {
        salt_feed: Some(traditional_salt()),
        ..SodaSettings::default()
    };
    let (_, p_state, p) = pure.solve(&model, SodaRoute::Leblanc).unwrap();
    let (graph, i_state, i) = impure.solve(&model, SodaRoute::Leblanc).unwrap();
    assert!(i_state.balance.closes(1e-8, 1e-8), "{:?}", i_state.balance);
    for node in &graph.nodes {
        let inputs: Vec<_> = node
            .inputs
            .iter()
            .map(|x| i_state.streams[x].clone())
            .collect();
        assert!(
            i_state.units[&node.id]
                .balance(&model, &inputs)
                .unwrap()
                .closes(1e-8, 1e-8),
            "{}",
            node.id
        );
    }
    let s = Phase::Solid;
    let design = traditional_salt();
    let per = |f: &str| {
        2.1 * design.impurities_kg_per_kg_nacl[f] * model.molar_mass("NaCl").unwrap()
            / model.molar_mass(f).unwrap()
    };
    // The same NaCl reacts, and the salt's sulfate adds soda; the product
    // stays pure Na2CO3 (the separation is unchanged, decision 2 (a)).
    let product = |st: &chemifacta_process::SteadyState| mol(st, "product", "Na2CO3", s, &model);
    let salt_sulfate = per("Na2SO4");
    assert!(product(&i_state) > product(&p_state));
    assert_eq!(i.product_mass_fraction, 1.0);
    // Acid: 1 mol + one per chloride of Mg or Ca.
    let acid = |st: &chemifacta_process::SteadyState| {
        mol(st, "sulfuric-acid", "H2SO4", Phase::Liquid, &model)
    };
    assert!((acid(&i_state) - acid(&p_state) - per("MgCl2") - per("CaCl2")).abs() < 1e-12);
    // HCl: two more for each of them (all of it goes to the gas here).
    let hcl = |st: &chemifacta_process::SteadyState| mol(st, "hot-hcl", "HCl", Phase::Gas, &model);
    assert!((hcl(&i_state) - hcl(&p_state) - 2.0 * (per("MgCl2") + per("CaCl2"))).abs() < 1e-12);
    // The water left with the HCl gas; without towers (the default capture
    // 0) it leaves with the uncaptured HCl as vapour.
    let water = 2.1 * 0.124 * model.molar_mass("NaCl").unwrap() / model.molar_mass("H2O").unwrap();
    assert!((mol(&i_state, "hot-hcl", "H2O", Phase::Gas, &model) - water).abs() < 1e-12);
    assert!((mol(&i_state, "hcl-emission", "H2O", Phase::Gas, &model) - water).abs() < 1e-12);
    // With towers, the captured share condenses into the acid.
    let towers = SodaSettings {
        hcl_capture_fraction: 0.6,
        ..impure.clone()
    };
    let (_, t_state, _) = towers.solve(&model, SodaRoute::Leblanc).unwrap();
    assert!(t_state.balance.closes(1e-8, 1e-8), "{:?}", t_state.balance);
    assert!((mol(&t_state, "hcl-emission", "H2O", Phase::Gas, &model) - 0.4 * water).abs() < 1e-12);
    let condensed = mol(&t_state, "hydrochloric-acid", "H2O", Phase::Liquid, &model)
        - mol(&t_state, "hcl-water", "H2O", Phase::Liquid, &model);
    assert!((condensed - 0.6 * water).abs() < 1e-12, "{condensed}");
    // Limestone follows the sulfate (1 + the salt's).
    let limestone = |st: &chemifacta_process::SteadyState| mol(st, "limestone", "CaCO3", s, &model);
    assert!((limestone(&i_state) / limestone(&p_state) - (1.0 + salt_sulfate)).abs() < 1e-12);
    // The inert solids leave with the residue.
    for (f, n) in [
        ("CaSO4", per("CaSO4") + per("CaCl2")),
        ("MgSO4", per("MgSO4") + per("MgCl2")),
        ("KCl", per("KCl")),
    ] {
        assert!(
            (mol(&i_state, "cas-residue", f, s, &model) - n).abs() < 1e-12,
            "{f}"
        );
    }
    // Per tonne: more acid and furnace fuel (the drying).
    let r = |m: &chemifacta_process::soda::SodaMetrics, k: &str| m.raw_materials_kg_per_t[k];
    assert!(r(&i, "H2SO4") > r(&p, "H2SO4"));
    // The salt's sulfate makes soda with its limestone: per tonne the same.
    assert!((r(&i, "CaCO3") / r(&p, "CaCO3") - 1.0).abs() < 1e-3);
    assert!(i.fuel_energy_gj_per_t > p.fuel_energy_gj_per_t);
    // Deterministic.
    let (_, again, _) = impure.solve(&model, SodaRoute::Leblanc).unwrap();
    assert_eq!(again.streams, i_state.streams);
}
