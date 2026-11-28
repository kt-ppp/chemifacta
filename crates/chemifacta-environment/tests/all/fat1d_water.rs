use chemifacta_environment::*;
use chemifacta_world::Region;
use std::collections::BTreeMap;

#[test]
fn glycerol_solute_preserves_aqueous_ph_and_conservation() {
    let region = Region::generate(17).unwrap();
    let mut env = Environment::from_region(region.truth()).unwrap();
    let water = Chemical::new("H2O", Phase::Liquid).unwrap();
    let glycerol = Chemical::new("C3H8O3", Phase::Aqueous).unwrap();
    let stock = Stock::new([
        (water, Micrograms(1_000_000_000_000)),
        (glycerol.clone(), Micrograms(50_000_000_000)),
    ])
    .unwrap();
    let ind = water_indicators(&stock).unwrap();
    assert!(
        ind.ph.value.is_some(),
        "glycerol must not block river pH: {:?}",
        ind
    );
    assert!((ind.ph.value.unwrap() - 7.0).abs() < 0.05);

    // Emit glycerol into a wet river node and advance days: it flows conservatively and keeps pH valid.
    let node_id = env.intakes()[0].water_node;
    let ind_before = env.water_indicators(node_id).unwrap();
    let emit_stock = Stock::new([(glycerol, Micrograms(10_000_000_000))]).unwrap();
    let pos = env.water_nodes()[&node_id].position;
    let emission = Emission {
        day: 1,
        facility_id: 99,
        port: "spent_lye".into(),
        release: Release::Water(node_id),
        position: pos,
        stock: emit_stock,
    };
    env.advance_day(DayForcing {
        day: 1,
        emissions: vec![emission],
        rain_mm_day: 0.0,
        withdrawals_liters: BTreeMap::new(),
    })
    .unwrap();
    let ind = env.water_indicators(node_id).unwrap();
    assert_eq!(
        ind.ph.value.is_some(),
        ind_before.ph.value.is_some(),
        "glycerol must not drop pH support on river node {node_id}"
    );
    // And adding C3H8O3 to a pH-valid electrolyte solution (H2O + NaCl) leaves pH intact:
    let nacl = Chemical::new("NaCl", Phase::Aqueous).unwrap();
    let mut with_salt = Stock::new([
        (
            Chemical::new("H2O", Phase::Liquid).unwrap(),
            Micrograms(1_000_000_000_000),
        ),
        (nacl, Micrograms(100_000_000)),
    ])
    .unwrap();
    let salt_only_ph = water_indicators(&with_salt).unwrap().ph.value;
    with_salt = Stock::new(
        with_salt
            .entries()
            .iter()
            .map(|(c, m)| (c.clone(), *m))
            .chain([(
                Chemical::new("C3H8O3", Phase::Aqueous).unwrap(),
                Micrograms(50_000_000_000),
            )]),
    )
    .unwrap();
    assert_eq!(water_indicators(&with_salt).unwrap().ph.value, salt_only_ph);
    assert!(salt_only_ph.is_some());
    assert!(env.full_conservation_audit().unwrap().balanced);
}

#[test]
fn hardness_caco3_mg_l_sums_dissolved_ca_and_mg() {
    let water = Chemical::new("H2O", Phase::Liquid).unwrap();
    let cacl2 = Chemical::new("CaCl2", Phase::Aqueous).unwrap();
    let mgcl2 = Chemical::new("MgCl2", Phase::Aqueous).unwrap();
    let e = chemifacta_core::element::ElementTable::builtin().unwrap();
    let mm = |f: &str| chemifacta_core::metallurgy::lot::species_molar_mass_formula(f, &e).unwrap();
    let caco3_kg_per_mol = mm("CaCO3");
    let ca_ug = (0.3_f64 * mm("CaCl2") * 1e9).round() as u128;
    let mg_ug = (0.2_f64 * mm("MgCl2") * 1e9).round() as u128;
    let stock = Stock::new([
        (water, Micrograms(1_000_000_000_000)),
        (cacl2, Micrograms(ca_ug)),
        (mgcl2, Micrograms(mg_ug)),
    ])
    .unwrap();
    let (ca, mg) = water_hardness_mol_per_kg(&stock).unwrap().unwrap();
    assert!((ca - 0.0003).abs() < 1e-8);
    assert!((mg - 0.0002).abs() < 1e-8);
    let hardness = water_hardness_caco3_mg_l(&stock).unwrap().unwrap();
    let expected = 0.0005 * caco3_kg_per_mol * 1e6;
    assert!(
        (hardness - expected).abs() < 1e-4,
        "{hardness} vs {expected}"
    );
}
