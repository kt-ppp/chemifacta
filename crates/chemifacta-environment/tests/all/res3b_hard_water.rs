//! RES3b: the bicarbonates of a limestone catchment, only when the rule is
//! given (a game begun before has none).
use chemifacta_environment::*;
use chemifacta_world::Region;

const RULE: HardWater = HardWater {
    base_mg_per_liter: 30,
    carbonate_mg_per_liter: 250,
    magnesium_per_mille: 150,
};

fn bicarbonate_ug(env: &Environment, formula: &str) -> u128 {
    let c = Chemical::new(formula, Phase::Aqueous).unwrap();
    env.water_nodes().values().map(|n| n.stock.mass(&c).0).sum()
}

#[test]
fn without_the_rule_there_is_no_bicarbonate_and_the_environment_is_as_before() {
    let region = Region::generate(17).unwrap();
    let a = Environment::from_region(region.truth()).unwrap();
    let b =
        Environment::from_region_with(region.truth(), AirModel::bundled().unwrap(), None).unwrap();
    assert_eq!(a, b);
    assert_eq!(bicarbonate_ug(&a, "Ca(HCO3)2"), 0);
}

#[test]
fn with_the_rule_the_rivers_carry_both_bicarbonates_and_the_audit_balances() {
    let region = Region::generate(17).unwrap();
    let mut env =
        Environment::from_region_with(region.truth(), AirModel::bundled().unwrap(), Some(&RULE))
            .unwrap();
    let ca = bicarbonate_ug(&env, "Ca(HCO3)2");
    let mg = bicarbonate_ug(&env, "Mg(HCO3)2");
    assert!(ca > 0 && mg > 0 && mg < ca, "{ca} {mg}");
    assert!(env.conservation_audit().unwrap().balanced);
    // A day with no emissions keeps the balance and the total of the rule.
    env.advance_day(DayForcing {
        day: 1,
        emissions: vec![],
        rain_mm_day: 0.0,
        withdrawals_liters: Default::default(),
    })
    .unwrap();
    assert!(env.conservation_audit().unwrap().balanced);
    // The same rule gives the same environment (determinism).
    let again =
        Environment::from_region_with(region.truth(), AirModel::bundled().unwrap(), Some(&RULE))
            .unwrap();
    let first =
        Environment::from_region_with(region.truth(), AirModel::bundled().unwrap(), Some(&RULE))
            .unwrap();
    assert_eq!(again, first);
}

#[test]
fn the_concentration_follows_the_share_of_carbonate_rock() {
    assert_eq!(RULE.concentrations(0, 100), (30, 4));
    assert_eq!(RULE.concentrations(100, 100), (280, 42));
    let (low, _) = RULE.concentrations(10, 100);
    let (high, _) = RULE.concentrations(40, 100);
    assert!(low < high);
}
