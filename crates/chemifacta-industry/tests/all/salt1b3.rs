//! SALT1b-3: the site evaluator pays bought salt by its delivered mass
//! (impurities and water included) at the salt price, and does not buy its
//! water twice; the pure-salt plans keep their costs.
use chemifacta_industry::scenario::*;
use chemifacta_industry::*;
use chemifacta_process::{
    ProcessModel,
    soda::{SaltFeedDesign, SodaRoute, SodaSettings},
};
use chemifacta_world::Region;
use std::collections::BTreeMap;

#[test]
fn an_impure_salt_is_paid_by_its_delivered_mass() {
    let region = Region::generate(0x4348_454d).unwrap();
    let scenario = omniscient_demo_scenario(&region, 40).unwrap();
    let knowledge = fully_surveyed_knowledge(&region).unwrap();
    let costs = Costs::bundled().unwrap();
    let evaluator = Evaluator {
        network: &scenario.network,
        catalog: &scenario.catalog,
        knowledge: &knowledge,
        terminals: &scenario.terminals,
        costs: &costs,
        product_t_per_day: 0.1,
    };
    let model = ProcessModel::soda().unwrap();
    let design = SaltFeedDesign {
        impurities_kg_per_kg_nacl: BTreeMap::from([
            ("MgCl2".into(), 0.031),
            ("CaSO4".into(), 0.006),
            ("Na2SO4".into(), 0.005),
        ]),
        water_kg_per_kg_nacl: 0.124,
    };
    let pure = ProcessPlan::solve(&model, SodaRoute::Leblanc, SodaSettings::default()).unwrap();
    let impure = ProcessPlan::solve(
        &model,
        SodaRoute::Leblanc,
        SodaSettings {
            salt_feed: Some(design.clone()),
            ..SodaSettings::default()
        },
    )
    .unwrap();
    let cost = |plan: &ProcessPlan| {
        evaluator
            .evaluate(plan, &scenario.candidates)
            .unwrap()
            .best()
            .unwrap()
            .costs
            .clone()
    };
    let (p, i) = (cost(&pure), cost(&impure));
    let salt_load = |plan: &ProcessPlan| {
        plan.metrics
            .location_loads
            .iter()
            .find(|l| l.port == "salt-intake:feed")
            .unwrap()
            .clone()
    };
    // Pure salt: the NaCl at the salt price, as before.
    let nacl = pure.metrics.raw_materials_kg_per_t["NaCl"];
    assert!((p["raw:salt"] - nacl * costs.salt_per_kg).abs() < 1e-9);
    // Impure salt: its whole delivered mass.
    let load = salt_load(&impure);
    assert!((i["raw:salt"] - load.mass_kg_per_t_product * costs.salt_per_kg).abs() < 1e-9);
    let nacl_i = impure.metrics.raw_materials_kg_per_t["NaCl"];
    assert!(load.mass_kg_per_t_product > nacl_i * (1.0 + 0.031 + 0.006 + 0.005 + 0.124 - 1e-6));
    // Its water is the salt's, not water bought.
    let water_in_salt = nacl_i * design.water_kg_per_kg_nacl;
    assert!(
        (impure.metrics.raw_materials_kg_per_t["water"] * costs.water_per_kg
            - water_in_salt * costs.water_per_kg
            - i["raw:water"])
            .abs()
            < 1e-9
    );
    // The chlorides' acid is a cost of the route.
    assert!(i["raw:sulfuric-acid"] > p["raw:sulfuric-acid"]);
}
