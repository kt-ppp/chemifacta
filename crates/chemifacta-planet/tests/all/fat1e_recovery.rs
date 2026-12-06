//! FAT1e in the planet: fitting the recovery to a soap works in a city
//! region opens that city's glycerin market beside its soap market, a save
//! replays the same days, and what cannot be done is refused. (The recovery
//! itself is tested in one region in the economy crate: the planet audits its
//! shipments, so feeds cannot be put in by hand here.)
use chemifacta_economy::{
    Ware,
    regional::{
        RegionalError,
        works::{GLYCERIN, KilnFuel, SoapInput, WorksReason, WorksRefusal},
    },
};
use chemifacta_planet::*;

use crate::fat1d_soapworks::{setup_world, wet_candidate, works_of};

const REGION: RegionNumber = 2;

fn refused<T: std::fmt::Debug>(result: Result<T>, want: WorksRefusal) {
    match result {
        Err(PlanetError::Regional(RegionalError::Works(r))) => assert_eq!(r, want),
        other => panic!("expected {want:?}, got {other:?}"),
    }
}

#[test]
fn the_recovery_opens_the_citys_glycerin_market_and_saves_replay() {
    let mut world = setup_world(&[REGION], true);
    let (_, at) = wet_candidate(&world, REGION);
    let input = SoapInput {
        batch_fat_grams: 1_360_000,
        tallow_percent: 60,
        fuel: KilnFuel::Coal,
    };
    let id = world.build_soap_works(REGION, at, input).unwrap();
    assert!(!world.economy().ware_market_started(Ware::Glycerin));
    assert_eq!(world.quote_glycerin_recovery(REGION, id).unwrap(), 1_700);
    let funds = world.economy().funds();
    assert_eq!(world.add_glycerin_recovery(REGION, id).unwrap(), 1_700);
    assert_eq!(world.economy().funds(), funds - 1_700);
    assert!(
        works_of(&world, REGION, id)
            .soapworks
            .unwrap()
            .recovery
            .is_some()
    );
    refused(
        world.add_glycerin_recovery(REGION, id),
        WorksRefusal::InvalidGlycerinRecovery,
    );
    // Nothing recovered yet: nothing to sell.
    refused(
        world.quote_ware(REGION, Ware::Glycerin),
        WorksRefusal::NoGlycerin,
    );
    refused(
        world.sell_ware(REGION, Ware::Glycerin),
        WorksRefusal::NoGlycerin,
    );
    assert_eq!(
        world
            .region(REGION)
            .unwrap()
            .industry()
            .works_item_kg(GLYCERIN)
            .unwrap(),
        0.0
    );
    // Every city's market clears at P0 at its opening.
    for n in [HOME_REGION, REGION] {
        let view = world
            .economy()
            .ware_view(Ware::Glycerin, n)
            .unwrap()
            .unwrap();
        assert!(
            (view.marginal_price_per_kg - 10.46).abs() < 1e-6,
            "{view:?}"
        );
        assert!(view.demand_kg_per_day > 0.0);
    }
    // Without feeds the works waits (the recovery changes nothing of that),
    // and a save replays the same days.
    world.advance_day().unwrap();
    assert!(matches!(
        works_of(&world, REGION, id).reason,
        Some(WorksReason::NoFuel | WorksReason::NoFat)
    ));
    let saved = world.save_json().unwrap();
    let mut twin = World::load_json(&saved).unwrap();
    assert_eq!(twin.save_json().unwrap(), saved);
    for _ in 0..5 {
        world.advance_day().unwrap();
        twin.advance_day().unwrap();
    }
    assert_eq!(world.save_json().unwrap(), twin.save_json().unwrap());
    assert!(world.conservation_audit().unwrap().balanced);
}
