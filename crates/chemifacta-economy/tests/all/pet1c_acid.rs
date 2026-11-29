//! PET1c: chamber acid out of a lead-chamber works' warehouse to the
//! petroleum bench (docs/process/PET1c.md).
use chemifacta_core::{element::ElementTable, metallurgy::lot::Component};
use chemifacta_economy::{Economy, LedgerCategory, regional::*};
use chemifacta_industry::{public::PublicScenario, scenario::fully_surveyed_knowledge};
use chemifacta_world::Region;

#[test]
fn chamber_acid_leaves_the_warehouse_as_a_lot_gram_for_gram() {
    let mut region = Region::generate(0x4348454d).unwrap();
    for report in fully_surveyed_knowledge(&region).unwrap().reports() {
        region.apply_survey(report.clone()).unwrap();
    }
    let mut runtime = RegionalIndustry::new(&mut region).unwrap();
    let mut account = Economy::new(77).unwrap();
    account
        .credit(LedgerCategory::Sale, 100_000_000, "PET1c test capital")
        .unwrap();
    let topology = PublicScenario::build(&region, region.knowledge()).unwrap();
    let city = region.truth().cities()[0].position;
    let candidate = topology
        .network
        .nodes()
        .values()
        .find(|n| n.position == city)
        .unwrap()
        .id;
    let works = runtime
        .build_design_in(
            &mut region,
            candidate,
            FactoryDesign::LeadChamber(LeadChamberPilotConditions {
                glover: true,
                ..LeadChamberPilotConditions::default()
            }),
            FactorySize::Pilot,
            0.25,
            None,
            Some(MerchantPrices::with_import_freight(10.026).unwrap()),
            &mut account,
            chemifacta_economy::LedgerRegion::HOME,
        )
        .unwrap();
    for _ in 0..8 {
        runtime.advance_day(&mut region, &mut account).unwrap();
    }
    let grams = |runtime: &RegionalIndustry| runtime.warehouse()[&works].total().unwrap().0;
    let before = grams(&runtime);
    assert!(before > 5_000_000_000, "{before}");

    let untouched = runtime.clone();
    assert!(runtime.issue_chamber_acid(works, 0).is_err());
    assert!(runtime.issue_chamber_acid(works, u64::MAX).is_err());
    assert!(runtime.issue_chamber_acid(works + 1, 1_000).is_err());
    assert_eq!(runtime, untouched);

    let lot = runtime.issue_chamber_acid(works, 2_000).unwrap();
    // The portion is rounded down to the microgram, species by species.
    assert!(before - grams(&runtime) <= 2_000_000_000);
    assert!(before - grams(&runtime) > 1_999_999_990);
    let table = ElementTable::builtin().unwrap();
    assert!((lot.mass_kg(&table).unwrap() - 2.0).abs() < 1e-6);
    assert!(lot.components.iter().all(|c| matches!(
        c,
        Component::Chemical { formula, .. } if formula == "H2SO4" || formula == "H2O"
    )));
    assert!(runtime.conservation_audit(&region).unwrap().balanced);
    let saved = runtime.save_json().unwrap();
    assert_eq!(
        RegionalIndustry::load_json(&saved, &region).unwrap(),
        runtime
    );
}
